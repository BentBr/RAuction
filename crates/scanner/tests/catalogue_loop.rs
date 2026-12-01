//! When the catalogue loop runs its passes: the search at once, the passes on listed items after
//! the first scan round, and the next sync soon when there was nothing to work on.
#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] fns: unwrap is the assertion, fixture arithmetic cannot overflow"
)]

#[path = "../../persistence/tests/common/mod.rs"]
mod db;
#[path = "common/fake_catalogue.rs"]
mod fake_catalogue;
#[path = "common/fixtures.rs"]
#[expect(dead_code, reason = "this test uses only the listing fixture")]
mod fixtures;

use std::sync::Arc;
use std::time::Duration;

use db::TestDb;
use fake_catalogue::FakeCatalogue;
use rauction_domain::{
    CatalogueSource, FixedClock, HouseId, SnapshotKind, SourceError, SystemMonotonic,
};
use rauction_persistence::{Db, store_snapshot};
use rauction_scanner::{
    CatalogueClocks, CatalogueSettings, CatalogueTiming, Shutdown, ShutdownTrigger, catalogue_loop,
};
use time::OffsetDateTime;
use time::macros::datetime;
use tokio::sync::watch;
use tokio::task::JoinHandle;

const NOW: OffsetDateTime = datetime!(2026-12-01 12:00 UTC);

const fn timing() -> CatalogueTiming {
    CatalogueTiming {
        period: Duration::from_mins(1),
        retry: Duration::from_mins(1),
        soon: Duration::from_millis(60),
        first_round_wait: Duration::from_mins(1),
    }
}

struct Running {
    test_db: TestDb,
    db: Db,
    source: Arc<FakeCatalogue>,
    round_done: watch::Sender<bool>,
    trigger: ShutdownTrigger,
    handle: JoinHandle<()>,
}

/// What the loop finds when it starts.
#[derive(Clone, Copy, Default)]
struct Setup {
    /// Listings are stored before the loop starts, as after a restart.
    listings_first: bool,
    /// Every search page fails until the test clears it.
    search_fails: bool,
    /// Every search page takes this long, so the test can act while the search runs.
    slow_search: Duration,
}

/// Start the loop over an empty database and a catalogue of items 1 and 2 plus the item 60 the
/// search misses.
async fn start(timing: CatalogueTiming) -> Running {
    start_with(timing, Setup::default()).await
}

async fn start_with(timing: CatalogueTiming, setup: Setup) -> Running {
    let test_db = TestDb::new().await;
    let db = Db::from(test_db.pool.clone());
    let mut fake = FakeCatalogue::new(2);
    fake.resolvable.insert(60);
    fake.page_delay = setup.slow_search;
    if setup.search_fails {
        fake.page_error = std::sync::Mutex::new(Some(SourceError::Status(500)));
    }
    let source = Arc::new(fake);
    let (round_done, first_round) = watch::channel(false);
    let (trigger, stop) = Shutdown::channel();
    let settings =
        CatalogueSettings { lookups_per_second: 1000, recheck_days: 30, tooltip_recheck_days: 90 };
    let clocks = CatalogueClocks {
        wall: Arc::new(FixedClock::new(NOW)),
        monotonic: Arc::new(SystemMonotonic::new()),
    };
    let shared = Arc::clone(&source);
    let as_source: Arc<dyn CatalogueSource> = shared;
    let pending = Running {
        test_db,
        db: db.clone(),
        source: Arc::clone(&source),
        round_done,
        trigger,
        handle: tokio::spawn(async {}),
    };
    if setup.listings_first {
        pending.store_listings().await;
    }
    let handle = tokio::spawn(catalogue_loop(
        db.clone(),
        as_source,
        clocks,
        settings,
        timing,
        first_round,
        stop,
    ));
    Running { handle, ..pending }
}

impl Running {
    /// What the first scan round stores: listings of items 1, 2 and 60.
    async fn store_listings(&self) {
        let listings: Vec<_> =
            [1, 2, 60].iter().zip(1_i64..).map(|(item, n)| fixtures::listing(n, *item)).collect();
        let (house, kind) = (HouseId(1), SnapshotKind::Items);
        store_snapshot(&self.db, house, kind, NOW, NOW, &listings, 0).await.unwrap();
    }

    fn syncs(&self) -> usize {
        self.source.page_calls.lock().unwrap().iter().filter(|after| **after == 0).count()
    }

    fn name_lookups(&self) -> Vec<i32> {
        self.source.item_calls.lock().unwrap().clone()
    }

    fn icon_lookups(&self) -> usize {
        self.source.icon_calls.lock().unwrap().len()
    }

    async fn finish(self) {
        self.trigger.trigger();
        tokio::time::timeout(Duration::from_secs(5), self.handle).await.unwrap().unwrap();
        self.test_db.teardown().await;
    }
}

/// Poll `condition` every 10 ms for up to five seconds.
async fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    for _ in 0..500 {
        if condition() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(condition(), "timed out waiting for {what}");
}

async fn quiet() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test]
async fn the_passes_on_listed_items_wait_for_the_first_scan_round() {
    let run = start(timing()).await;
    eventually("the search", || run.syncs() == 1).await;
    quiet().await;
    assert!(run.name_lookups().is_empty(), "no name lookup before the first round");
    assert_eq!(run.icon_lookups(), 0, "no icon lookup before the first round");
    assert!(run.source.tooltip_calls.lock().unwrap().is_empty(), "no tooltip before it either");

    run.store_listings().await;
    run.round_done.send_replace(true);

    eventually("the icons", || run.icon_lookups() == 3).await;
    assert_eq!(run.name_lookups(), vec![60], "the item the search missed is named");
    let mut tooltips = run.source.tooltip_calls.lock().unwrap().clone();
    tooltips.sort_unstable();
    assert_eq!(tooltips, vec![1, 2], "the listed items of the search get their tooltips");
    assert_eq!(run.syncs(), 1, "all in the first sync");
    run.finish().await;
}

#[tokio::test]
async fn listings_stored_while_the_search_runs_do_not_open_the_wait_for_the_first_round() {
    let slow = Setup { slow_search: Duration::from_millis(300), ..Setup::default() };
    let run = start_with(timing(), slow).await;
    eventually("the search to start", || run.syncs() == 1).await;
    run.store_listings().await;

    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(run.syncs() >= 1, "the search ran");
    assert!(run.name_lookups().is_empty(), "the first round has not finished: still waiting");

    run.round_done.send_replace(true);

    eventually("the name lookup", || run.name_lookups() == vec![60]).await;
    run.finish().await;
}

#[tokio::test]
async fn a_first_round_that_never_ends_does_not_block_the_sync_for_ever() {
    let mut waits = timing();
    waits.first_round_wait = Duration::from_millis(150);
    let run = start(waits).await;
    run.store_listings().await;

    eventually("the name lookup", || run.name_lookups() == vec![60]).await;

    run.finish().await;
}

#[tokio::test]
async fn a_stop_while_waiting_for_the_first_round_ends_the_loop() {
    let run = start(timing()).await;
    eventually("the search", || run.syncs() == 1).await;

    run.finish().await;
}

#[tokio::test]
async fn a_sync_that_found_listings_is_followed_by_the_usual_period() {
    let run = start(timing()).await;
    run.store_listings().await;
    run.round_done.send_replace(true);
    eventually("the icons", || run.icon_lookups() == 3).await;

    quiet().await;

    assert_eq!(run.syncs(), 1, "the next sync is a period away, not soon");
    run.finish().await;
}

#[tokio::test]
async fn a_sync_without_any_listing_repeats_only_the_passes_on_listed_items_soon_and_then_finds_them()
 {
    let run = start(timing()).await;
    run.round_done.send_replace(true);
    eventually("the search", || run.syncs() == 1).await;
    quiet().await;
    assert!(run.name_lookups().is_empty(), "nothing to look up yet");

    run.store_listings().await;

    eventually("the name lookup", || run.name_lookups() == vec![60]).await;
    eventually("the icons", || run.icon_lookups() == 3).await;
    quiet().await;
    assert_eq!(run.syncs(), 1, "the repeats did not search the catalogue again");
    run.finish().await;
}

#[tokio::test]
async fn listings_that_exist_at_start_do_not_wait_for_a_fresh_scan_round() {
    let run = start_with(timing(), Setup { listings_first: true, ..Setup::default() }).await;

    eventually("the name lookup without a round", || run.name_lookups() == vec![60]).await;

    eventually("the icons", || run.icon_lookups() == 3).await;
    run.finish().await;
}

#[tokio::test]
async fn a_failed_search_does_not_keep_the_passes_on_listed_items_from_running() {
    let run = start_with(
        timing(),
        Setup { listings_first: true, search_fails: true, ..Setup::default() },
    )
    .await;

    eventually("the name lookups", || run.name_lookups().contains(&60)).await;

    assert!(run.syncs() >= 1, "the search was tried");
    run.finish().await;
}

#[tokio::test]
async fn a_failed_search_is_retried_after_the_retry_period_and_then_the_period_applies() {
    let mut quick = timing();
    quick.retry = Duration::from_millis(80);
    let run =
        start_with(quick, Setup { listings_first: true, search_fails: true, ..Setup::default() })
            .await;
    // The passes on listed items run after the failed search: it has failed by then.
    eventually("the passes after the failed search", || run.name_lookups().contains(&60)).await;
    *run.source.page_error.lock().unwrap() = None;

    eventually("the retried search", || run.syncs() >= 2).await;
    quiet().await;
    let settled = run.syncs();
    quiet().await;

    assert_eq!(run.syncs(), settled, "after a good search the period applies again");
    let stored = sqlx::query_scalar!("SELECT count(*) FROM items WHERE name <> ''")
        .fetch_one(&run.test_db.pool)
        .await
        .unwrap();
    assert!(stored >= Some(2), "the retried search stored the items: {stored:?}");
    run.finish().await;
}
