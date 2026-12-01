-- The daily half of `listed_item_ids` (migration 0019) read every `item_daily` row of the
-- window, so its cost grew with the window and with the history. An index on (item_id, day)
-- lets it skip from one distinct item ID to the next, as the active-listings half does, and
-- ask each only for its first row since `since`; the window is no longer read.
--
-- Measured on a copy of the dev data with 21 million daily rows (30 days) and a two day window,
-- the distinct IDs took 131 ms with `GROUP BY` and 17 ms with this probe; on the dev data
-- itself (0.7 million rows, two days) the daily half went from 104 ms to 25 ms, the function
-- from 402 ms to 43 ms and the unresolved-item candidate query from 656 ms to 249 ms.
--
-- The new index also answers the lookups by item ID alone that `item_daily_item` served, so
-- that index goes.
CREATE INDEX item_daily_item_day ON item_daily (item_id, day);
DROP INDEX item_daily_item;

CREATE OR REPLACE FUNCTION listed_item_ids(since date) RETURNS SETOF integer
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE active(item_id) AS (
        (SELECT item_id FROM listings WHERE ended_at IS NULL ORDER BY item_id LIMIT 1)
        UNION ALL
        SELECT (SELECT l.item_id FROM listings l
                WHERE l.ended_at IS NULL AND l.item_id > active.item_id
                ORDER BY l.item_id LIMIT 1)
        FROM active WHERE active.item_id IS NOT NULL
    ), daily(item_id) AS (
        (SELECT item_id FROM item_daily WHERE day >= since ORDER BY item_id LIMIT 1)
        UNION ALL
        SELECT (SELECT d.item_id FROM item_daily d
                WHERE d.item_id > daily.item_id AND d.day >= since
                ORDER BY d.item_id LIMIT 1)
        FROM daily WHERE daily.item_id IS NOT NULL
    )
    SELECT item_id FROM active WHERE item_id IS NOT NULL
    UNION
    SELECT item_id FROM daily WHERE item_id IS NOT NULL
$$;
