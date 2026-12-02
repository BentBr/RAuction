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

/// The item lists read the statistics of the newest scans in this form. The table keeps every
/// scan of the retention window, so the rows must come through the primary key.
#[tokio::test]
async fn the_statistics_of_the_newest_scans_are_read_through_the_primary_key() {
    let db = TestDb::new().await;
    sqlx::query(
        "INSERT INTO scans (id, house_id, kind, started_at, source_modified_at, status) \
         SELECT g, 110, CASE WHEN g % 2 = 0 THEN 'items' ELSE 'commodities' END, \
                now() - (40 - g) * interval '1 hour', now() - (40 - g) * interval '1 hour', 'ok' \
         FROM generate_series(1, 40) g",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO item_stats (scan_id, house_id, item_id, variant, min_price, median_price, \
                                 quantity, listing_count, at) \
         SELECT s, 110, i, '', 100, 120, 5, 1, now() - (40 - s) * interval '1 hour' \
         FROM generate_series(1, 40) s, generate_series(1, 5000) i",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE scans, item_stats").execute(&db.pool).await.unwrap();

    let plan: Vec<String> = sqlx::query_scalar(
        "EXPLAIN WITH latest AS ( \
             SELECT DISTINCT ON (house_id, kind) id FROM scans \
             WHERE house_id IN (110, 113, 116) AND status = 'ok' \
             ORDER BY house_id, kind, source_modified_at DESC NULLS LAST \
         ) \
         SELECT s.house_id, s.item_id, min(s.min_price), sum(s.quantity) \
         FROM item_stats s WHERE s.scan_id = ANY(ARRAY(SELECT id FROM latest)) \
         GROUP BY s.house_id, s.item_id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();

    let plan = plan.join("\n");
    assert!(plan.contains("item_stats_pkey"), "through the primary key: {plan}");
    assert!(!plan.contains("Seq Scan on item_stats"), "not the whole table: {plan}");
    db.teardown().await;
}
