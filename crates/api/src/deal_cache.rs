//! In-memory cache of the candidates of the suggested buys.
//!
//! Finding the candidates takes a few hundred milliseconds on a large market,
//! so they are kept per market and the parameters of that query until the market's
//! newest scan changes or [`TTL`] has passed, whichever comes first. Scoring, the filters
//! that do not change the query and the ranking run per request on the cached candidates. The number
//! of entries is bounded: when full, expired entries go first, then the oldest.
//! Concurrent requests for the same key share one computation: the first one
//! computes, the others wait for its result instead of querying again. The key
//! carries the UTC date, so a result never outlives midnight.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rauction_domain::{DealInput, DealParams, HouseId, ScanId};
use time::{Date, Duration, OffsetDateTime};
use tokio::sync::OnceCell;

use crate::error::ApiError;

/// How long an entry stays valid without a new scan.
pub const TTL: Duration = Duration::minutes(5);
/// The most entries kept.
pub const MAX_ENTRIES: usize = 64;
/// The most weight kept in all entries together; an entry weighs its candidates plus their
/// price levels (see [`weight`]), which is cheap to count.
///
/// A candidate with its variant text is about 100 bytes and a price level 16, so counting every
/// level as a whole candidate overestimates and 250 000 units stay below about 30 MB, however
/// many keys callers invent. A large market has a few thousand candidates with a few levels
/// each, so dozens of entries still fit.
pub const MAX_WEIGHT: usize = 250_000;

/// A market, the UTC date and what the candidate query depends on.
///
/// That is the window, the minimum days and sold per day, the minimum discount, the auction
/// house cut (the discount is measured against the price after the cut, so two houses with
/// different cuts never share candidates) and the category. Everything else (the share cap,
/// the deposit rate, the item, sold, price and cost filters) is applied to the cached
/// candidates per request.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DealKey {
    house: HouseId,
    today: Date,
    window_days: u16,
    min_days: u16,
    min_sold_per_day: u32,
    min_discount_bps: u32,
    ah_cut_bps: u32,
    class_id: Option<i32>,
    subclass_id: Option<i32>,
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
            ah_cut_bps: params.ah_cut.get(),
            class_id: params.filter.class_id,
            subclass_id: params.filter.subclass_id,
        }
    }
}

/// What an entry costs against [`MAX_WEIGHT`]: its candidates plus all their price levels.
#[must_use]
pub fn weight(deals: &[DealInput]) -> usize {
    deals.iter().fold(deals.len(), |sum, input| sum.saturating_add(input.cheapest.len()))
}

#[derive(Debug)]
struct Entry {
    weight: usize,
    scan: Option<ScanId>,
    stored_at: OffsetDateTime,
    deals: Arc<Vec<DealInput>>,
}

impl Entry {
    fn is_fresh(&self, scan: Option<ScanId>, now: OffsetDateTime) -> bool {
        self.scan == scan
            && now >= self.stored_at
            && self.stored_at.checked_add(TTL).is_some_and(|expiry| now < expiry)
    }
}

/// What one computation came to; every request that waited for it gets the same outcome.
type Outcome = Result<Arc<Vec<DealInput>>, ApiError>;

/// One computation per key and scan: the first request fills it, the others wait for it. The
/// scan is part of the key, so a request for a newer scan never joins an older computation.
type Gate = Arc<OnceCell<Outcome>>;

/// What a gate belongs to: the parameters and the scan the deals are computed for.
type GateKey = (DealKey, Option<ScanId>);

/// Removes the gate of a key once the last request using it is done, however it ends
/// (a result, a failure or a dropped request).
struct GateGuard<'a> {
    cache: &'a DealCache,
    key: &'a GateKey,
    /// Left empty after the drop has handed the gate back.
    gate: Gate,
}

impl Drop for GateGuard<'_> {
    fn drop(&mut self) {
        let gate = std::mem::take(&mut self.gate);
        self.cache.release(self.key, gate);
    }
}

#[derive(Debug, Default)]
pub struct DealCache {
    entries: Mutex<HashMap<DealKey, Entry>>,
    gates: Mutex<HashMap<GateKey, Gate>>,
}

impl DealCache {
    fn entries(&self) -> MutexGuard<'_, HashMap<DealKey, Entry>> {
        // A panic while the lock was held cannot leave a half-written entry: every
        // update is one insert or remove, so the data is usable after a poison.
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The cached candidates when they were stored for this `scan` less than [`TTL`] ago.
    #[must_use]
    pub fn lookup(
        &self,
        key: &DealKey,
        scan: Option<ScanId>,
        now: OffsetDateTime,
    ) -> Option<Arc<Vec<DealInput>>> {
        let entries = self.entries();
        entries.get(key).filter(|e| e.is_fresh(scan, now)).map(|e| Arc::clone(&e.deals))
    }

    /// Keep `deals` for `key`, evicting if the cache is full. A result for an older scan than the
    /// one stored never replaces it: a slow computation that ends after a newer scan's must not
    /// put its stale figures back.
    pub fn store(
        &self,
        key: DealKey,
        scan: Option<ScanId>,
        now: OffsetDateTime,
        deals: Arc<Vec<DealInput>>,
    ) {
        let mut entries = self.entries();
        if entries.get(&key).is_some_and(|stored| stored.scan > scan) {
            return;
        }
        let size = weight(&deals);
        if size > MAX_WEIGHT {
            // Too big to keep: the request that computed it still gets it.
            return;
        }
        entries.remove(&key);
        entries.retain(|_, e| e.is_fresh(e.scan, now));
        while entries.len() >= MAX_ENTRIES
            || entries.values().fold(size, |sum, e| sum.saturating_add(e.weight)) > MAX_WEIGHT
        {
            let oldest = entries.iter().min_by_key(|(_, e)| e.stored_at).map(|(k, _)| k.clone());
            let Some(oldest) = oldest else { break };
            entries.remove(&oldest);
        }
        entries.insert(key, Entry { weight: size, scan, stored_at: now, deals });
    }

    /// The cached deals for `key`, or the result of `load`, which runs once however many
    /// identical requests (same parameters and scan) arrive meanwhile: the others wait and get
    /// its result, a failure included. A failure goes only to the requests that were already
    /// waiting when the computation ended; it is not cached and a request arriving afterwards
    /// computes again. A request
    /// dropped mid-computation hands the computation to a waiting request, and leaves
    /// nothing behind when there is none.
    ///
    /// # Errors
    /// Whatever `load` returns.
    pub async fn get_or_compute<F, Fut>(
        &self,
        key: DealKey,
        scan: Option<ScanId>,
        now: OffsetDateTime,
        load: F,
    ) -> Result<Arc<Vec<DealInput>>, ApiError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Vec<DealInput>, ApiError>>,
    {
        if let Some(hit) = self.lookup(&key, scan, now) {
            return Ok(hit);
        }
        let gate_key = (key.clone(), scan);
        let guard = GateGuard { cache: self, key: &gate_key, gate: self.gate(&gate_key) };
        guard
            .gate
            .get_or_init(|| async {
                let outcome = match self.lookup(&key, scan, now) {
                    Some(hit) => Ok(hit),
                    None => load().await.map(|deals| {
                        let deals = Arc::new(deals);
                        self.store(key, scan, now, Arc::clone(&deals));
                        deals
                    }),
                };
                // From here on a new request starts its own computation; the requests that
                // already hold this gate still get its outcome.
                self.detach(&gate_key, &guard.gate);
                outcome
            })
            .await
            .clone()
    }

    fn gates(&self) -> MutexGuard<'_, HashMap<GateKey, Gate>> {
        self.gates.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn gate(&self, key: &GateKey) -> Gate {
        let mut gates = self.gates();
        Arc::clone(gates.entry(key.clone()).or_default())
    }

    /// Stop new requests from joining `gate`, once its computation has ended.
    fn detach(&self, key: &GateKey, gate: &Gate) {
        let mut gates = self.gates();
        if gates.get(key).is_some_and(|held| Arc::ptr_eq(held, gate)) {
            gates.remove(key);
        }
    }

    /// Hand a request's `gate` back and forget it when no other request holds it (and it is
    /// still the one registered for `key`). The request's own reference is dropped under the
    /// lock, so two requests finishing at once cannot both see the other's reference and leave
    /// the entry behind.
    fn release(&self, key: &GateKey, gate: Gate) {
        let mut gates = self.gates();
        let registered = gates.get(key).is_some_and(|held| Arc::ptr_eq(held, &gate));
        drop(gate);
        if registered && gates.get(key).is_some_and(|held| Arc::strong_count(held) <= 1) {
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
    use rauction_domain::{Bps, Copper, DealFilter, DepositRate, ItemId, Variant};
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
            deposit_rate: DepositRate::new(2000).unwrap(),
            filter: DealFilter::default(),
        }
    }

    fn key(window_days: u16) -> DealKey {
        DealKey::new(HouseId(1), TODAY, &params(window_days))
    }

    #[test]
    fn only_what_changes_the_candidate_query_is_part_of_the_key() {
        let with = |filter: DealFilter| {
            DealKey::new(HouseId(1), TODAY, &DealParams { filter, ..params(14) })
        };
        let none = DealFilter::default();
        let categories = [
            DealFilter { class_id: Some(2), ..none },
            DealFilter { class_id: Some(2), subclass_id: Some(7), ..none },
        ];
        assert_eq!(with(none), key(14), "no filter is the plain key");
        assert_ne!(with(categories[0]), key(14), "a class");
        assert_ne!(with(categories[0]), with(categories[1]), "a subclass");
        let post = DealFilter {
            max_sold_per_day: Some(60),
            price_min: Some(Copper(1)),
            price_max: Some(Copper(9)),
            max_cost: Some(Copper(5)),
            item_id: Some(ItemId(7)),
            ..none
        };
        assert_eq!(with(post), key(14), "the post-filters are applied per request");
        let other_share = DealParams {
            max_share: Bps::new(10).unwrap(),
            deposit_rate: DepositRate::new(10_000).unwrap(),
            ..params(14)
        };
        assert_eq!(
            DealKey::new(HouseId(1), TODAY, &other_share),
            key(14),
            "the share and the deposit rate too"
        );
        let other_cut = DealParams { ah_cut: Bps::new(1500).unwrap(), ..params(14) };
        assert_ne!(
            DealKey::new(HouseId(1), TODAY, &other_cut),
            key(14),
            "the cut moves the discount threshold of the candidates"
        );
        let other_discount = DealParams { min_discount: Bps::new(0).unwrap(), ..params(14) };
        assert_ne!(DealKey::new(HouseId(1), TODAY, &other_discount), key(14), "the discount");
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

    fn deal_list(profit: i64) -> Arc<Vec<DealInput>> {
        Arc::new(vec![DealInput {
            item_id: ItemId(1),
            variant: Variant::default(),
            reference_price: Copper(profit),
            days: 1,
            sold_per_day: 1,
            cheapest: vec![(Copper(1), 1)],
            next_price: None,
            vendor_price: None,
        }])
    }

    fn profit_of(cache: &DealCache, scan: i64, at: OffsetDateTime) -> Option<i64> {
        cache
            .lookup(&key(14), Some(ScanId(scan)), at)
            .and_then(|deals| deals.first().map(|deal| deal.reference_price.0))
    }

    #[test]
    fn a_result_for_an_older_scan_never_replaces_a_newer_one() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(2)), T0, deal_list(200));

        // The computation for scan 1 was slower and ends after scan 2's.
        cache.store(key(14), Some(ScanId(1)), T0 + Duration::seconds(30), deal_list(100));

        assert_eq!(profit_of(&cache, 2, T0 + Duration::minutes(1)), Some(200), "scan 2 is kept");
        assert_eq!(profit_of(&cache, 1, T0 + Duration::minutes(1)), None, "scan 1 is not served");
        assert_eq!(cache.len(), 1, "one entry");
    }

    #[test]
    fn a_newer_scan_replaces_an_older_one_and_the_same_scan_refreshes_it() {
        let cache = DealCache::default();
        cache.store(key(14), Some(ScanId(1)), T0, deal_list(100));

        cache.store(key(14), Some(ScanId(2)), T0 + Duration::minutes(1), deal_list(200));
        assert_eq!(profit_of(&cache, 2, T0 + Duration::minutes(2)), Some(200), "newer wins");
        cache.store(key(14), Some(ScanId(2)), T0 + Duration::minutes(4), deal_list(300));

        assert_eq!(profit_of(&cache, 2, T0 + Duration::minutes(8)), Some(300), "same scan: fresh");
        cache.store(key(14), None, T0 + Duration::minutes(5), deal_list(1));
        assert_eq!(profit_of(&cache, 2, T0 + Duration::minutes(6)), Some(300), "no scan is older");
    }

    #[tokio::test]
    async fn a_slow_computation_for_an_old_scan_does_not_overwrite_the_newer_scans_entry() {
        let cache = DealCache::default();
        let (release, gate) = tokio::sync::oneshot::channel::<()>();
        let slow_old = cache.get_or_compute(key(14), Some(ScanId(1)), T0, || async {
            assert!(gate.await.is_ok(), "the newer scan releases the older computation");
            Ok::<_, ApiError>(deal_list(100).as_ref().clone())
        });
        let fast_new = async {
            let fresh = cache
                .get_or_compute(key(14), Some(ScanId(2)), T0, || async {
                    Ok::<_, ApiError>(deal_list(200).as_ref().clone())
                })
                .await;
            assert!(release.send(()).is_ok(), "the older computation is waiting");
            fresh
        };

        let (old, new) = tokio::join!(slow_old, fast_new);

        assert_eq!(old.unwrap().first().map(|d| d.reference_price.0), Some(100), "its own result");
        assert_eq!(new.unwrap().first().map(|d| d.reference_price.0), Some(200), "the new result");
        assert_eq!(profit_of(&cache, 2, T0), Some(200), "cache: scan 2");
        assert_eq!(profit_of(&cache, 1, T0), None, "scan 1 not stored");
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
            Ok::<_, ApiError>(Vec::new())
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
            Ok::<_, ApiError>(Vec::new())
        };
        let (a, b) = tokio::join!(
            cache.get_or_compute(key(7), Some(ScanId(1)), T0, ok),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, ok),
        );
        assert!(a.is_ok() && b.is_ok());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2, "one per key");

        let failing = cache
            .get_or_compute(key(21), Some(ScanId(1)), T0, || async {
                Err::<Vec<DealInput>, ApiError>(ApiError::Unavailable)
            })
            .await;
        assert!(matches!(failing, Err(ApiError::Unavailable)), "the error comes back");
        assert!(cache.lookup(&key(21), Some(ScanId(1)), T0).is_none(), "nothing cached");
        let retry = cache.get_or_compute(key(21), Some(ScanId(1)), T0, ok).await;
        assert!(retry.is_ok(), "the next request computes again");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3, "the retry queried");
        assert_eq!(cache.pending(), 0, "no gate is left behind");
    }

    #[tokio::test]
    async fn waiters_receive_the_failure_of_the_computation_they_waited_for() {
        let cache = DealCache::default();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let failing = || async {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            for _ in 0..5 {
                tokio::task::yield_now().await;
            }
            Err::<Vec<DealInput>, ApiError>(ApiError::Unavailable)
        };

        let (a, b, c) = tokio::join!(
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, failing),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, failing),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, failing),
        );

        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1, "queried once");
        assert!(matches!(a, Err(ApiError::Unavailable)), "the first request gets the failure");
        assert!(matches!(b, Err(ApiError::Unavailable)), "a waiter gets the failure");
        assert!(matches!(c, Err(ApiError::Unavailable)), "a waiter gets the failure");
        assert_eq!(cache.pending(), 0, "no gate is left behind");
    }

    #[tokio::test]
    async fn a_cancelled_computation_leaves_no_gate_and_the_next_request_computes() {
        let cache = DealCache::default();
        let never = || async {
            std::future::pending::<()>().await;
            Ok::<Vec<DealInput>, ApiError>(Vec::new())
        };
        let cancelled = tokio::time::timeout(
            std::time::Duration::from_millis(20),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, never),
        )
        .await;
        assert!(cancelled.is_err(), "the request was dropped mid-computation");
        assert_eq!(cache.pending(), 0, "the gate entry went with the request");

        let next = cache
            .get_or_compute(key(14), Some(ScanId(1)), T0, || async {
                Ok::<_, ApiError>(Vec::new())
            })
            .await;
        assert!(next.is_ok(), "the next request computes normally");
    }

    #[tokio::test]
    async fn a_request_for_a_newer_scan_does_not_join_the_computation_of_an_older_one() {
        let cache = DealCache::default();
        let newer_calls = std::sync::atomic::AtomicUsize::new(0);
        let older = cache.get_or_compute(key(14), Some(ScanId(1)), T0, || async {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            Ok::<Vec<DealInput>, ApiError>(Vec::new())
        });
        let newer = async {
            tokio::task::yield_now().await;
            cache
                .get_or_compute(key(14), Some(ScanId(2)), T0, || async {
                    newer_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok::<Vec<DealInput>, ApiError>(Vec::new())
                })
                .await
        };

        let (a, b) = tokio::join!(older, newer);

        assert!(a.is_ok() && b.is_ok(), "both answered");
        assert_eq!(
            newer_calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "the newer scan computed for itself instead of taking the older result"
        );
        assert_eq!(cache.pending(), 0, "no gate is left behind");
    }

    #[tokio::test]
    async fn a_failure_goes_only_to_requests_that_were_already_waiting() {
        let cache = DealCache::default();
        let failing = || async {
            for _ in 0..5 {
                tokio::task::yield_now().await;
            }
            Err::<Vec<DealInput>, ApiError>(ApiError::Unavailable)
        };
        let never_called = || async { Ok::<Vec<DealInput>, ApiError>(Vec::new()) };
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let mut leader = Box::pin(cache.get_or_compute(key(14), Some(ScanId(1)), T0, failing));
        assert!(leader.as_mut().poll(&mut cx).is_pending(), "the leader is computing");
        let mut waiter = Box::pin(cache.get_or_compute(key(14), Some(ScanId(1)), T0, never_called));
        assert!(waiter.as_mut().poll(&mut cx).is_pending(), "the waiter waits for it");

        let led = leader.await;
        let late = cache
            .get_or_compute(key(14), Some(ScanId(1)), T0, || async {
                Ok::<Vec<DealInput>, ApiError>(Vec::new())
            })
            .await;
        let shared = waiter.await;

        assert!(matches!(led, Err(ApiError::Unavailable)), "the leader fails");
        assert!(matches!(shared, Err(ApiError::Unavailable)), "the waiter shares the failure");
        assert!(late.is_ok(), "a request arriving afterwards computes itself: {late:?}");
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

    /// One candidate whose price ladder makes the whole list weigh `weight`.
    fn weighing(weight: usize) -> Arc<Vec<DealInput>> {
        Arc::new(vec![DealInput {
            item_id: ItemId(1),
            variant: Variant::default(),
            reference_price: Copper(1),
            days: 1,
            sold_per_day: 1,
            cheapest: vec![(Copper(1), 1); weight.saturating_sub(1)],
            next_price: None,
            vendor_price: None,
        }])
    }

    #[test]
    fn the_weight_counts_candidates_and_price_levels() {
        assert_eq!(weight(&[]), 0);
        assert_eq!(weight(&weighing(7)), 7, "one candidate and six levels");
    }

    #[test]
    fn the_total_weight_is_bounded_and_the_oldest_goes_first() {
        let cache = DealCache::default();
        let third = MAX_WEIGHT / 3;
        for (window, seconds) in [(1, 1), (2, 2), (3, 3)] {
            cache.store(
                key(window),
                Some(ScanId(1)),
                T0 + Duration::seconds(seconds),
                weighing(third),
            );
        }
        assert_eq!(cache.len(), 3, "all three fit");

        cache.store(key(4), Some(ScanId(1)), T0 + Duration::seconds(10), weighing(third));

        let at = T0 + Duration::seconds(11);
        assert!(!some(&cache, &key(1), 1, at), "the oldest made room");
        assert!(some(&cache, &key(2), 1, at) && some(&cache, &key(3), 1, at), "the others stay");
        assert!(some(&cache, &key(4), 1, at), "the new one is in");
    }

    #[test]
    fn a_large_entry_evicts_as_many_as_it_needs() {
        let cache = DealCache::default();
        for window in 1..=3 {
            let at = T0 + Duration::seconds(i64::from(window));
            cache.store(key(window), Some(ScanId(1)), at, weighing(MAX_WEIGHT / 4));
        }
        cache.store(key(9), Some(ScanId(1)), T0 + Duration::seconds(10), weighing(MAX_WEIGHT));
        assert_eq!(cache.len(), 1, "only the entry that fills the budget is left");
    }

    #[test]
    fn an_entry_above_the_budget_is_not_stored_and_evicts_nothing() {
        let cache = DealCache::default();
        cache.store(key(1), Some(ScanId(1)), T0, weighing(10));

        cache.store(key(2), Some(ScanId(1)), T0, weighing(MAX_WEIGHT + 1));

        assert!(some(&cache, &key(1), 1, T0), "the stored entry stays");
        assert!(!some(&cache, &key(2), 1, T0), "the oversized one is not kept");
        assert_eq!(cache.len(), 1);
    }

    #[tokio::test]
    async fn an_oversized_result_is_answered_and_still_computed_once_for_concurrent_requests() {
        let cache = DealCache::default();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let load = || async {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            for _ in 0..5 {
                tokio::task::yield_now().await;
            }
            Ok::<_, ApiError>(weighing(MAX_WEIGHT + 1).as_ref().clone())
        };

        let (a, b) = tokio::join!(
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, load),
            cache.get_or_compute(key(14), Some(ScanId(1)), T0, load),
        );

        assert_eq!(weight(&a.unwrap()), MAX_WEIGHT + 1, "answered in full");
        assert_eq!(weight(&b.unwrap()), MAX_WEIGHT + 1, "the waiter gets it too");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1, "one computation");
        assert!(cache.is_empty(), "nothing is kept");
        assert_eq!(cache.pending(), 0, "no gate is left behind");
    }
}
