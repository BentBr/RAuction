-- The IDs of the items that have an active listing or an `item_daily` row since `since`: the
-- items a catalogue pass looks at. The distinct IDs of the active listings are found by
-- skipping from one ID to the next on the index (about eight thousand probes on the dev data),
-- where reading every active listing (1.6 million rows there) took seconds. The daily rows are
-- read by their window here; migration 0020 gives that half the same skipping.
CREATE FUNCTION listed_item_ids(since date) RETURNS SETOF integer
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE active(item_id) AS (
        (SELECT item_id FROM listings WHERE ended_at IS NULL ORDER BY item_id LIMIT 1)
        UNION ALL
        SELECT (SELECT l.item_id FROM listings l
                WHERE l.ended_at IS NULL AND l.item_id > active.item_id
                ORDER BY l.item_id LIMIT 1)
        FROM active WHERE active.item_id IS NOT NULL
    )
    SELECT item_id FROM active WHERE item_id IS NOT NULL
    UNION
    SELECT item_id FROM item_daily WHERE day >= since
$$;
