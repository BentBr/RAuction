//! In-memory cache of scored suggested buys.
//!
//! Finding the candidates takes a few hundred milliseconds on a large market,
//! so the ranked result is kept per market and parameters until the market's
//! newest scan changes or [`TTL`] has passed, whichever comes first. The number
//! of entries is bounded: when full, expired entries go first, then the oldest.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rauction_domain::{Deal, DealParams, HouseId, ScanId};
use time::{Duration, OffsetDateTime};

/// How long an entry stays valid without a new scan.
pub const TTL: Duration = Duration::minutes(5);
/// The most entries kept.
pub const MAX_ENTRIES: usize = 64;

/// A market and the parameters its suggested buys were scored with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DealKey {
    house: HouseId,
    window_days: u16,
    min_days: u16,
    min_sold_per_day: u32,
    min_discount_bps: u32,
    max_share_bps: u32,
    ah_cut_bps: u32,
}

impl DealKey {
    #[must_use]
    pub const fn new(house: HouseId, params: &DealParams) -> Self {
        Self {
            house,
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

#[derive(Debug, Default)]
pub struct DealCache {
    entries: Mutex<HashMap<DealKey, Entry>>,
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
    use time::macros::datetime;

    use super::*;

    const T0: OffsetDateTime = datetime!(2026-11-30 10:00 UTC);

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
        DealKey::new(HouseId(1), &params(window_days))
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
    fn parameters_and_markets_have_their_own_entries() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(1)), T0, Arc::new(Vec::new()));

        assert!(!some(&cache, &key(7), 1, T0), "other window");
        let other_house = DealKey::new(HouseId(2), &params(14));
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
