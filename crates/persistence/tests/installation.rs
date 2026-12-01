mod common;

use common::TestDb;
use rauction_persistence::{PersistenceError, ensure_installation, verify_installation};

#[tokio::test]
async fn empty_database_stores_the_region_and_nothing_for_the_ruleset() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu").await.unwrap();

    let row: (String, Option<i32>) = sqlx::query_as("SELECT region, ruleset_id FROM installation")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(row, ("eu".to_owned(), None), "only the region is stored");
    db.teardown().await;
}

#[tokio::test]
async fn same_region_again_is_ok_and_keeps_one_row() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu").await.unwrap();
    ensure_installation(&db.pool, "eu").await.unwrap();

    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM installation").fetch_one(&db.pool).await.unwrap();
    assert_eq!(count, 1, "still one row");
    db.teardown().await;
}

#[tokio::test]
async fn a_database_that_stored_a_ruleset_before_still_matches_by_region() {
    let db = TestDb::new().await;
    sqlx::query("INSERT INTO installation (region, ruleset_id) VALUES ('eu', 15)")
        .execute(&db.pool)
        .await
        .unwrap();

    ensure_installation(&db.pool, "eu").await.unwrap();
    db.teardown().await;
}

#[tokio::test]
async fn different_region_is_a_mismatch() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu").await.unwrap();

    let err = ensure_installation(&db.pool, "us").await.unwrap_err();
    match err {
        PersistenceError::InstallationMismatch { stored, configured } => {
            assert_eq!((stored.as_str(), configured.as_str()), ("eu", "us"), "regions");
        }
        other => panic!("expected InstallationMismatch, got {other:?}"),
    }
    db.teardown().await;
}

#[tokio::test]
async fn a_second_row_cannot_be_inserted_by_raw_sql() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu").await.unwrap();

    let duplicate =
        sqlx::query("INSERT INTO installation (region) VALUES ('us')").execute(&db.pool).await;
    assert!(duplicate.is_err(), "the primary key blocks a second row");

    let forged = sqlx::query("INSERT INTO installation (only_row, region) VALUES (false, 'us')")
        .execute(&db.pool)
        .await;
    assert!(forged.is_err(), "the check constraint blocks only_row = false");
    db.teardown().await;
}

#[tokio::test]
async fn verifying_an_empty_database_passes_and_writes_nothing() {
    let db = TestDb::new().await;

    verify_installation(&db.pool, "eu").await.unwrap();

    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM installation").fetch_one(&db.pool).await.unwrap();
    assert_eq!(count, 0, "the scanner stores the region, not a reader");
    db.teardown().await;
}

#[tokio::test]
async fn verifying_accepts_the_stored_region_and_refuses_another() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu").await.unwrap();

    verify_installation(&db.pool, "eu").await.unwrap();
    let err = verify_installation(&db.pool, "us").await.unwrap_err();

    assert!(
        matches!(&err, PersistenceError::InstallationMismatch { stored, configured }
            if stored == "eu" && configured == "us"),
        "{err:?}"
    );
    db.teardown().await;
}
