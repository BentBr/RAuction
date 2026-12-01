//! The session of the writer's transaction and the timings it reports.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns: unwrap is the assertion"
)]

mod common;
#[path = "common/scan.rs"]
#[expect(dead_code, reason = "this file uses part of the shared helpers")]
mod scan;

use std::sync::Arc;
use std::time::Duration;

use common::TestDb;
use rauction_domain::{SnapshotKind, StepMonotonic, TimeLeft};
use rauction_persistence::{ScanResult, StoreOptions, StoreTimings, store_snapshot_with};
use scan::{HOUSE, listing, t0};

/// Records the settings in force whenever the writer inserts statistics, inside its transaction.
async fn record_settings_on_stats_insert(db: &TestDb) {
    for statement in [
        "CREATE TABLE seen_settings (synchronous_commit text, work_mem text)",
        "CREATE FUNCTION note_settings() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
             INSERT INTO seen_settings VALUES (current_setting('synchronous_commit'), \
                                               current_setting('work_mem')); \
             RETURN NULL; END $$",
        "CREATE TRIGGER note_settings AFTER INSERT ON item_stats \
             FOR EACH STATEMENT EXECUTE FUNCTION note_settings()",
    ] {
        sqlx::query(statement).execute(&db.pool).await.unwrap();
    }
}

#[tokio::test]
async fn the_writer_keeps_synchronous_commit_and_raises_work_mem_inside_its_transaction() {
    let db = TestDb::new().await;
    record_settings_on_stats_insert(&db).await;

    let options = StoreOptions::default();
    let listings = [listing(1, 1, 1, 100, TimeLeft::Long)];
    store_snapshot_with(&db.pool, HOUSE, SnapshotKind::Items, t0(), t0(), &listings, &options)
        .await
        .unwrap();

    let seen: (String, String) =
        sqlx::query_as("SELECT synchronous_commit, work_mem FROM seen_settings")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(
        seen,
        ("on".to_owned(), "64MB".to_owned()),
        "a lost commit would be a publication the scanner never fetches again"
    );
    let after: String =
        sqlx::query_scalar("SELECT current_setting('work_mem')").fetch_one(&db.pool).await.unwrap();
    assert_eq!(after, "4MB", "the larger work_mem ends with the transaction");
    db.teardown().await;
}

#[tokio::test]
async fn the_timings_come_from_the_clock_in_the_options() {
    let db = TestDb::new().await;
    let step = Duration::from_millis(1);
    let options =
        StoreOptions { timer: Arc::new(StepMonotonic::new(step)), ..StoreOptions::default() };
    let listings = [listing(1, 1, 1, 100, TimeLeft::Long)];

    let result =
        store_snapshot_with(&db.pool, HOUSE, SnapshotKind::Items, t0(), t0(), &listings, &options)
            .await
            .unwrap();

    let ScanResult::Stored { timings, .. } = result else { panic!("not stored: {result:?}") };
    let one = step;
    assert_eq!(
        timings,
        StoreTimings {
            guards: one,
            stage: one,
            decreases: one,
            retract: one,
            update: one,
            insert: one,
            close: one,
            item_stats: one,
            daily: one,
            touch: one,
            commit: one,
        },
        "every step is one reading of the step clock"
    );
    assert_eq!(timings.total(), step * 11, "eleven steps");
    db.teardown().await;
}
