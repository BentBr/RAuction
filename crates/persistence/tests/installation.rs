mod common;

use common::TestDb;
use rauction_persistence::{PersistenceError, ensure_installation};

#[tokio::test]
async fn empty_database_stores_region_and_ruleset() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu", 1).await.unwrap();

    let row: (String, i32) = sqlx::query_as("SELECT region, ruleset_id FROM installation")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(row, ("eu".to_owned(), 1), "the pair is stored");
    db.teardown().await;
}

#[tokio::test]
async fn same_pair_again_is_ok_and_keeps_one_row() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu", 1).await.unwrap();
    ensure_installation(&db.pool, "eu", 1).await.unwrap();

    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM installation").fetch_one(&db.pool).await.unwrap();
    assert_eq!(count, 1, "still one row");
    db.teardown().await;
}

#[tokio::test]
async fn different_ruleset_is_a_mismatch() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu", 1).await.unwrap();

    let err = ensure_installation(&db.pool, "eu", 2).await.unwrap_err();
    match err {
        PersistenceError::InstallationMismatch { stored, configured } => {
            assert_eq!((stored.region.as_str(), stored.ruleset_id), ("eu", 1), "stored pair");
            assert_eq!(
                (configured.region.as_str(), configured.ruleset_id),
                ("eu", 2),
                "configured pair"
            );
        }
        other => panic!("expected InstallationMismatch, got {other:?}"),
    }
    db.teardown().await;
}

#[tokio::test]
async fn different_region_is_a_mismatch() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu", 1).await.unwrap();

    let err = ensure_installation(&db.pool, "us", 1).await.unwrap_err();
    assert!(matches!(err, PersistenceError::InstallationMismatch { .. }), "region differs");
    db.teardown().await;
}

#[tokio::test]
async fn a_second_row_cannot_be_inserted_by_raw_sql() {
    let db = TestDb::new().await;
    ensure_installation(&db.pool, "eu", 1).await.unwrap();

    let duplicate = sqlx::query("INSERT INTO installation (region, ruleset_id) VALUES ('eu', 2)")
        .execute(&db.pool)
        .await;
    assert!(duplicate.is_err(), "the primary key blocks a second row");

    let forged = sqlx::query(
        "INSERT INTO installation (only_row, region, ruleset_id) VALUES (false, 'eu', 2)",
    )
    .execute(&db.pool)
    .await;
    assert!(forged.is_err(), "the check constraint blocks only_row = false");
    db.teardown().await;
}
