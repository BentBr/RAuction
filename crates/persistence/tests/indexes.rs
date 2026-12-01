//! Indexes the queries rely on that no other test would notice missing.

mod common;

use common::TestDb;

#[tokio::test]
async fn placeholder_items_are_indexed_by_their_failed_lookup_time() {
    let db = TestDb::new().await;

    let definition: Option<String> = sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes \
         WHERE tablename = 'items' AND indexname = 'items_placeholder_lookup_failed'",
    )
    .fetch_optional(&db.pool)
    .await
    .unwrap();

    let definition = definition.expect("the partial index exists");
    assert!(definition.contains("(lookup_failed_at)"), "keyed by the failure time: {definition}");
    assert!(
        definition.contains("WHERE (name = ''::text)"),
        "partial on placeholders: {definition}"
    );
    db.teardown().await;
}

#[tokio::test]
async fn the_retry_selection_of_placeholders_uses_that_index() {
    let db = TestDb::new().await;
    sqlx::query(
        "INSERT INTO items (id, name, quality, class_id, subclass_id, level, required_level, \
                            icon_url, synced_at, lookup_failed_at) \
         SELECT g, CASE WHEN g % 100 = 0 THEN '' ELSE 'Item ' || g END, 'COMMON', 0, 0, 1, 1, '', \
                now(), now() - interval '10 days' \
         FROM generate_series(1, 20000) g",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE items").execute(&db.pool).await.unwrap();

    let plan: Vec<String> = sqlx::query_scalar(
        "EXPLAIN SELECT id FROM items WHERE name = '' AND lookup_failed_at < now() - interval '7 days'",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();

    let plan = plan.join("\n");
    assert!(plan.contains("items_placeholder_lookup_failed"), "no sequential scan: {plan}");
    db.teardown().await;
}
