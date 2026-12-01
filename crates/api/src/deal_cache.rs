//! In-memory cache of scored suggested buys.
//!
//! Finding the candidates takes a few hundred milliseconds on a large market,
//! so the ranked result is kept per market and parameters until the market's
//! newest scan changes or [`TTL`] has passed, whichever comes first. The number
//! of entries is bounded: when full, expired entries go first, then the oldest.
//! Concurrent requests for the same key share one computation: the first one
//! computes, the others wait for its result instead of querying again. The key
//! carries the UTC date, so a result never outlives midnight.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rauction_domain::{Deal, DealParams, HouseId, ScanId};
use time::{Date, Duration, OffsetDateTime};

/// How long an entry stays valid without a new scan.
pub const TTL: Duration = Duration::minutes(5);
/// The most entries kept.
pub const MAX_ENTRIES: usize = 64;

/// A market, the UTC date and the parameters its suggested buys were scored with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DealKey {
    house: HouseId,
    today: Date,
    window_days: u16,
    min_days: u16,
    min_sold_per_day: u32,
    min_discount_bps: u32,
    max_share_bps: u32,
    ah_cut_bps: u32,
}

impl DealKey {
    #[must_use]
    pub const fn new(house: HouseId, today: Date, params: &DealParams) -> Self {
        Self {
            house,
            today,
            window_days: params.window_days,
            min_days: params.min_days,
            min_sold_per_day: params.min_sold_per_day,
            min_discount_bps: params.min_discount.get(),
            max_share_bps: params.max_share.get(),
            ah_cut_bps: params.ah_cut.get(),
        }
    }
}

#[derive(Debug)]
struct Entry {
    scan: Option<ScanId>,
    stored_at: OffsetDateTime,
    deals: Arc<Vec<Deal>>,
}

impl Entry {
    fn is_fresh(&self, scan: Option<ScanId>, now: OffsetDateTime) -> bool {
        self.scan == scan
            && now >= self.stored_at
            && self.stored_at.checked_add(TTL).is_some_and(|expiry| now < expiry)
    }
}

/// One computation at a time per key.
type Gate = Arc<tokio::sync::Mutex<()>>;

#[derive(Debug, Default)]
pub struct DealCache {
    entries: Mutex<HashMap<DealKey, Entry>>,
    gates: Mutex<HashMap<DealKey, Gate>>,
}

impl DealCache {
    fn entries(&self) -> MutexGuard<'_, HashMap<DealKey, Entry>> {
        // A panic while the lock was held cannot leave a half-written entry: every
        // update is one insert or remove, so the data is usable after a poison.
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The cached ranked deals when they were stored for this `scan` less than [`TTL`] ago.
    #[must_use]
    pub fn lookup(
        &self,
        key: &DealKey,
        scan: Option<ScanId>,
        now: OffsetDateTime,
    ) -> Option<Arc<Vec<Deal>>> {
        let entries = self.entries();
        entries.get(key).filter(|e| e.is_fresh(scan, now)).map(|e| Arc::clone(&e.deals))
    }

    /// Keep `deals` for `key`, evicting if the cache is full.
    pub fn store(
        &self,
        key: DealKey,
        scan: Option<ScanId>,
        now: OffsetDateTime,
        deals: Arc<Vec<Deal>>,
    ) {
        let mut entries = self.entries();
        if entries.len() >= MAX_ENTRIES && !entries.contains_key(&key) {
            entries.retain(|_, e| e.is_fresh(e.scan, now));
        }
        if entries.len() >= MAX_ENTRIES && !entries.contains_key(&key) {
            let oldest = entries.iter().min_by_key(|(_, e)| e.stored_at).map(|(k, _)| k.clone());
            if let Some(oldest) = oldest {
                entries.remove(&oldest);
            }
        }
        entries.insert(key, Entry { scan, stored_at: now, deals });
    }

    /// The cached deals for `key`, or the result of `load`, which runs once however many
    /// identical requests arrive meanwhile: the others wait and use its result. A failed
    /// `load` is not cached and the next request tries again.
    ///
    /// # Errors
    /// Whatever `load` returns.
    pub async fn get_or_compute<E, F, Fut>(
        &self,
        key: DealKey,
        scan: Option<ScanId>,
        now: OffsetDateTime,
        load: F,
    ) -> Result<Arc<Vec<Deal>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Vec<Deal>, E>>,
    {
        if let Some(hit) = self.lookup(&key, scan, now) {
            return Ok(hit);
        }
        let gate = self.gate(&key);
        let outcome = {
            let _turn = gate.lock().await;
            if let Some(hit) = self.lookup(&key, scan, now) {
                Ok(hit)
            } else {
                load().await.map(|deals| {
                    let deals = Arc::new(deals);
                    self.store(key.clone(), scan, now, Arc::clone(&deals));
                    deals
                })
            }
        };
        self.release(&key, &gate);
        outcome
    }

    fn gates(&self) -> MutexGuard<'_, HashMap<DealKey, Gate>> {
        self.gates.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn gate(&self, key: &DealKey) -> Gate {
        let mut gates = self.gates();
        Arc::clone(gates.entry(key.clone()).or_default())
    }

    /// Forget the gate of `key` when nobody else waits on it (the map and `gate` hold it).
    fn release(&self, key: &DealKey, gate: &Gate) {
        let mut gates = self.gates();
        if gates
            .get(key)
            .is_some_and(|held| Arc::ptr_eq(held, gate) && Arc::strong_count(held) <= 2)
        {
            gates.remove(key);
        }
    }

    /// Computations in flight or waiting, for tests.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.gates().len()
    }

    /// Entries currently held, for tests.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use rauction_domain::Bps;
    use time::macros::{date, datetime};

    use super::*;

    const T0: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);
    const TODAY: Date = date!(2026 - 11 - 30);

    fn params(window_days: u16) -> DealParams {
        DealParams {
            window_days,
            min_days: 5,
            min_sold_per_day: 20,
            min_discount: Bps::new(2500).unwrap(),
            max_share: Bps::new(2000).unwrap(),
            ah_cut: Bps::new(500).unwrap(),
        }
    }

    fn key(window_days: u16) -> DealKey {
        DealKey::new(HouseId(1), TODAY, &params(window_days))
    }

    fn some(cache: &DealCache, k: &DealKey, scan: i64, at: OffsetDateTime) -> bool {
        cache.lookup(k, Some(ScanId(scan)), at).is_some()
    }

    #[test]
    fn an_entry_is_served_until_the_scan_changes() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(1)), T0, Arc::new(Vec::new()));

        assert!(some(&cache, &key(14), 1, T0 + Duration::minutes(1)), "same scan");
        assert!(!some(&cache, &key(14), 2, T0 + Duration::minutes(1)), "a new scan");
        assert!(cache.lookup(&key(14), None, T0).is_none(), "no scan is another state");
    }

    #[test]
    fn an_entry_expires_after_five_minutes() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(1)), T0, Arc::new(Vec::new()));

        assert!(some(&cache, &key(14), 1, T0 + Duration::seconds(299)), "just inside");
        assert!(!some(&cache, &key(14), 1, T0 + TTL), "exactly five minutes");
        assert!(!some(&cache, &key(14), 1, T0 - Duration::seconds(1)), "a clock going back");
    }

    #[test]
    fn the_date_is_part_of_the_key_so_nothing_outlives_midnight() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(1)), T0, Arc::new(Vec::new()));

        let tomorrow = DealKey::new(HouseId(1), date!(2026 - 12 - 01), &params(14));
        assert!(
            cache.lookup(&tomorrow, Some(ScanId(1)), T0).is_none(),
            "a new UTC date is a new key"
        );
    }

    #[tokio::test]
    async fn concurrent_identical_requests_share_one_computation() {
        let cache = DealCache::default();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let load = || async {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            // Hand control back so the other requests run while this one is "querying".
            for _ in 0..5 {
                tokio::task::yield_now().await;
            }
            Ok::<_, ()>(Vec::new())
        };

        let (a, b, c) = tokio::join!(
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, load),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, load),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, load),
        );

        assert!(a.is_ok() && b.is_ok() && c.is_ok(), "all answered");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1, "queried once");
        assert!(Arc::ptr_eq(&a.unwrap(), &c.unwrap()), "the same result is shared");
        assert_eq!(cache.pending(), 0, "no gate is left behind");
    }

    #[tokio::test]
    async fn different_keys_compute_independently_and_a_failure_is_not_cached() {
        let cache = DealCache::default();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let ok = || async {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok::<_, ()>(Vec::new())
        };
        let (a, b) = tokio::join!(
            cache.get_or_compute(key(7), Some(ScanId(1)), T0, ok),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, ok),
        );
        assert!(a.is_ok() && b.is_ok());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2, "one per key");

        let failing = cache
            .get_or_compute(key(21), Some(ScanId(1)), T0, || async { Err::<Vec<Deal>, _>("boom") })
            .await;
        assert_eq!(failing.unwrap_err(), "boom", "the error comes back");
        assert!(cache.lookup(&key(21), Some(ScanId(1)), T0).is_none(), "nothing cached");
        let retry = cache.get_or_compute(key(21), Some(ScanId(1)), T0, ok).await;
        assert!(retry.is_ok(), "the next request computes again");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3, "the retry queried");
        assert_eq!(cache.pending(), 0, "no gate is left behind");
    }

    #[test]
    fn parameters_and_markets_have_their_own_entries() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(1)), T0, Arc::new(Vec::new()));

        assert!(!some(&cache, &key(7), 1, T0), "other window");
        let other_house = DealKey::new(HouseId(2), TODAY, &params(14));
        assert!(!some(&cache, &other_house, 1, T0), "other market");
    }

    #[test]
    fn the_number_of_entries_is_bounded_and_the_oldest_goes_first() {
        let cache = DealCache::default();
        let count = u16::try_from(MAX_ENTRIES).unwrap();
        for window in 1..=count {
            let at = T0 + Duration::seconds(i64::from(window));
            cache.store(key(window), Some(ScanId(1)), at, Arc::new(Vec::new()));
        }
        assert_eq!(cache.len(), MAX_ENTRIES, "full");

        cache.store(
            key(count + 1),
            Some(ScanId(1)),
            T0 + Duration::seconds(100),
            Arc::new(Vec::new()),
        );

        assert_eq!(cache.len(), MAX_ENTRIES, "still bounded");
        assert!(!some(&cache, &key(1), 1, T0 + Duration::seconds(101)), "the oldest was evicted");
        assert!(some(&cache, &key(count + 1), 1, T0 + Duration::seconds(101)), "the new one is in");
    }

    #[test]
    fn a_full_cache_drops_expired_entries_before_fresh_ones() {
        let cache = DealCache::default();
        let count = u16::try_from(MAX_ENTRIES).unwrap();
        cache.store(key(1), Some(ScanId(1)), T0, Arc::new(Vec::new()));
        for window in 2..=count {
            cache.store(
                key(window),
                Some(ScanId(1)),
                T0 + Duration::minutes(10),
                Arc::new(Vec::new()),
            );
        }

        cache.store(
            key(count + 1),
            Some(ScanId(1)),
            T0 + Duration::minutes(10),
            Arc::new(Vec::new()),
        );

        assert_eq!(cache.len(), MAX_ENTRIES, "one expired entry made room");
        assert!(some(&cache, &key(2), 1, T0 + Duration::minutes(10)), "fresh entries stay");
    }

    #[test]
    fn replacing_a_key_does_not_evict_others() {
        let cache = DealCache::default();
        cache.store(key(1), Some(ScanId(1)), T0, Arc::new(Vec::new()));
        cache.store(key(2), Some(ScanId(1)), T0, Arc::new(Vec::new()));
        cache.store(key(1), Some(ScanId(2)), T0, Arc::new(Vec::new()));

        assert_eq!(cache.len(), 2, "same key replaced");
        assert!(!cache.is_empty(), "not empty");
    }
}
