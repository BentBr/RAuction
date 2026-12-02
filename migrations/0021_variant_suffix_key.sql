-- A variant is what the game's auction house lists as one entry: one item with one suffix. The
-- key used to carry the auction's modifiers as well (`b:12719;m:28=5249`, `m:28=7566`), but the
-- only modifier the auctions carry is type 28, a content tuning (scaling) id, and the game shows
-- auctions that differ only in it as one item. The key is now the sorted bonus list ids alone
-- (`b:12719`, empty for the plain item), as `Variant::from_bonus_lists` builds it.
--
-- This migration rewrites every stored key to that form and merges the rows that then share a
-- key, each step one set-based statement:
--
-- 1. `listings` and `sales_est` are rows per auction (keyed by house and auction, and by `id`):
--    only their key is rewritten.
-- 2. `item_stats` (one row per scan and key): the rows of one scan that collapse onto one key
--    become one row. min_price: the least minimum. median_price: the median of the rows' medians
--    weighted by `listing_count` (each is a median over listings; the lower median as
--    `percentile_disc(0.5)` takes it). quantity, listing_count: the sums. house_id, at: the same
--    in every merged row. The true median of the merged listings is not stored anywhere, so this
--    median is an approximation for the merged past rows; rows written afterwards are exact.
-- 3. `item_daily` (one row per house, item, key and UTC day) is derived by the scan writer from
--    `item_stats` and `sales_est` (`recompute_daily` in `crates/persistence/src/scan_sql/stats.rs`).
--    For a day whose statistics and sales are both still complete (the conditions are at the
--    statement below) the merged rows are rebuilt from the merged statistics and the sales with
--    exactly that statement's aggregation, so they equal what the writer builds from the merged
--    statistics: minimum, average quantity and the sold columns are exact, the median is the
--    median of the merged per-scan medians (each itself merged by rule). For the other days
--    the rows are merged by rule: min_price the least listed minimum (the least of all when no
--    row was listed), median_price the median of the medians weighted by `avg_quantity` (the
--    lowest when nothing was listed), avg_quantity, sold_qty and sold_count the sums,
--    median_sold_price the median of the sold medians weighted by `sold_count` (null when none
--    has one). Those merged medians and the summed average quantity are approximations for days
--    whose per-scan rows are pruned.
-- 4. A check constraint on each table refuses a key with a modifier part, so a scanner of an
--    older version that still runs fails loudly instead of writing keys that are never merged.
-- 5. The planner statistics of the four tables are refreshed.

-- The key without its modifier part. Idempotent: a key in the new form is returned unchanged.
CREATE FUNCTION variant_suffix_key(key text) RETURNS text
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE AS $$
    SELECT ltrim(regexp_replace(key, '(^|;)m:[^;]*', '', 'g'), ';')
$$;

UPDATE listings SET variant = variant_suffix_key(variant) WHERE variant LIKE '%m:%';

UPDATE sales_est SET variant = variant_suffix_key(variant) WHERE variant LIKE '%m:%';

WITH touched AS (
    SELECT DISTINCT scan_id, item_id, variant_suffix_key(variant) AS key
    FROM item_stats
    WHERE variant LIKE '%m:%'
), gone AS (
    DELETE FROM item_stats s
    USING touched t
    WHERE s.scan_id = t.scan_id AND s.item_id = t.item_id
      AND (s.variant = t.key OR (s.variant LIKE '%m:%' AND variant_suffix_key(s.variant) = t.key))
    RETURNING s.scan_id, s.house_id, s.item_id, t.key, s.min_price, s.median_price, s.quantity,
              s.listing_count, s.at
), ranked AS (
    SELECT g.*,
           sum(g.listing_count) OVER (PARTITION BY g.scan_id, g.item_id, g.key
                                      ORDER BY g.median_price ROWS UNBOUNDED PRECEDING) AS running,
           sum(g.listing_count) OVER (PARTITION BY g.scan_id, g.item_id, g.key) AS total
    FROM gone g
)
INSERT INTO item_stats (scan_id, house_id, item_id, variant, min_price, median_price, quantity,
                        listing_count, at)
SELECT scan_id, min(house_id), item_id, key, min(min_price),
       min(median_price) FILTER (WHERE running * 2 >= total),
       sum(quantity)::int8, sum(listing_count)::int4, min(at)
FROM ranked
GROUP BY scan_id, item_id, key;

-- The daily keys that collapse, remembered for the exact rebuild below.
CREATE TEMP TABLE variant_merge_daily ON COMMIT DROP AS
SELECT DISTINCT house_id, item_id, day, variant_suffix_key(variant) AS key
FROM item_daily
WHERE variant LIKE '%m:%';

-- The house days whose statistics and sales are both still complete (see 3. above). The prune
-- deletes `item_stats` and `sales_est` older than the statistics retention, oldest first, but
-- keeps the statistics of the newest `ok` scan of each house and kind however old, and deletes
-- sales with no such exception; the two tables are pruned by separate statements, so an
-- interrupted prune can leave statistics whose sales are gone. A day is exact only when
--   (a) every `ok` scan of the house that day still has its statistics (or listed nothing);
--   (b) it is later than the first day of the house with statistics of a scan that is not such a
--       kept newest scan: that first day may have lost scans whose rows were deleted already, and
--       a day before it can only hold kept statistics. A house whose only statistics are kept
--       newest scans has an exact day only when it has no daily row before that day (its very
--       first scans) and the day is less than 8 days old: the earlier scans of a kept scan's day
--       lose their statistics after the statistics retention and their scan rows after the
--       scans retention, and then (a) can no longer see them. Both retentions are at least 8
--       days (`rauction-config` refuses less), so no scan row of such a young day can have been
--       deleted and (a) sees every scan of it;
--   (c) it is later than the first day of the house's oldest remaining sale (sales go oldest
--       first, so every sale after that day is still there, while that day itself can be cut in
--       the middle), or the house's daily rows of that day record no sold unit, so nothing can be
--       lost. A house without any sale row passes (c) only through its daily rows.
-- Every other day is merged by rule, which never drops what the daily rows hold. In the normal
-- case the current day is later than both first days and stays exact; an installation whose data
-- starts on the current day has its first day merged by rule.
CREATE TEMP TABLE variant_merge_exact_days ON COMMIT DROP AS
WITH kept AS (
    SELECT DISTINCT ON (house_id, kind) id
    FROM scans
    WHERE status = 'ok'
    ORDER BY house_id, kind, source_modified_at DESC NULLS LAST
), scan_days AS (
    SELECT s.house_id, (s.source_modified_at AT TIME ZONE 'UTC')::date AS day,
           bool_and(s.listing_count = 0
                    OR EXISTS (SELECT 1 FROM item_stats st WHERE st.scan_id = s.id)) AS complete
    FROM scans s
    WHERE s.status = 'ok' AND s.source_modified_at IS NOT NULL
    GROUP BY 1, 2
), first_stats AS (
    SELECT s.house_id, min((s.source_modified_at AT TIME ZONE 'UTC')::date) AS day
    FROM scans s
    WHERE s.status = 'ok' AND s.source_modified_at IS NOT NULL
      AND s.id NOT IN (SELECT id FROM kept)
      AND EXISTS (SELECT 1 FROM item_stats st WHERE st.scan_id = s.id)
    GROUP BY s.house_id
), first_sales AS (
    SELECT house_id, (min(at) AT TIME ZONE 'UTC')::date AS day
    FROM sales_est
    GROUP BY house_id
)
SELECT d.house_id, d.day
FROM scan_days d
LEFT JOIN first_stats f ON f.house_id = d.house_id
LEFT JOIN first_sales fs ON fs.house_id = d.house_id
WHERE d.complete
  AND CASE WHEN f.day IS NOT NULL THEN d.day > f.day
           ELSE d.day > (now() AT TIME ZONE 'UTC')::date - 8
                AND NOT EXISTS (SELECT 1 FROM item_daily x
                                WHERE x.house_id = d.house_id AND x.day < d.day)
      END
  AND (d.day > fs.day
       OR NOT EXISTS (SELECT 1 FROM item_daily x
                      WHERE x.house_id = d.house_id AND x.day = d.day AND x.sold_count > 0));

-- Merge by rule (every touched day; the exact days are rebuilt right after).
WITH gone AS (
    DELETE FROM item_daily d
    USING variant_merge_daily t
    WHERE d.house_id = t.house_id AND d.item_id = t.item_id AND d.day = t.day
      AND (d.variant = t.key OR (d.variant LIKE '%m:%' AND variant_suffix_key(d.variant) = t.key))
    RETURNING d.house_id, d.day, d.item_id, t.key, d.min_price, d.median_price, d.avg_quantity,
              d.sold_qty, d.sold_count, d.median_sold_price
), ranked AS (
    SELECT g.*,
           sum(g.avg_quantity) OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key
                                     ORDER BY g.median_price ROWS UNBOUNDED PRECEDING) AS running,
           sum(g.avg_quantity) OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key) AS total,
           sum(g.sold_count) FILTER (WHERE g.median_sold_price IS NOT NULL)
               OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key
                     ORDER BY g.median_sold_price NULLS LAST ROWS UNBOUNDED PRECEDING)
               AS sold_running,
           sum(g.sold_count) FILTER (WHERE g.median_sold_price IS NOT NULL)
               OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key) AS sold_total
    FROM gone g
)
INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, avg_quantity,
                        sold_qty, sold_count, median_sold_price)
SELECT house_id, day, item_id, key,
       COALESCE(min(min_price) FILTER (WHERE avg_quantity > 0), min(min_price)),
       min(median_price) FILTER (WHERE running * 2 >= total),
       sum(avg_quantity)::int8, sum(sold_qty)::int8, sum(sold_count)::int4,
       min(median_sold_price) FILTER (WHERE median_sold_price IS NOT NULL
                                        AND sold_running * 2 >= sold_total)
FROM ranked
GROUP BY house_id, item_id, day, key;

-- Rebuild the merged rows of the exact days with the scan writer's aggregation (the same
-- statement as `recompute_daily`; its existing row is the one merged by rule just above).
WITH day AS (
    SELECT t.day AS d, t.house_id, t.item_id, t.key AS variant, l.n AS listed_n, l.min_price,
           l.median_price, l.avg_quantity, so.n AS sold_n, so.qty AS sold_qty,
           so.min_price AS sold_min, so.median_price AS sold_median
    FROM variant_merge_daily t
    JOIN variant_merge_exact_days ex ON ex.house_id = t.house_id AND ex.day = t.day
    CROSS JOIN LATERAL (
        SELECT count(*) AS n, min(s.min_price) AS min_price,
               percentile_disc(0.5) WITHIN GROUP (ORDER BY s.median_price) AS median_price,
               round(avg(s.quantity))::int8 AS avg_quantity
        FROM item_stats s
        WHERE s.house_id = t.house_id AND s.item_id = t.item_id AND s.variant = t.key
          AND s.at >= (t.day::timestamp AT TIME ZONE 'UTC')
          AND s.at < ((t.day + 1)::timestamp AT TIME ZONE 'UTC')
    ) l
    CROSS JOIN LATERAL (
        SELECT count(*)::int4 AS n, sum(e.quantity)::int8 AS qty, min(e.unit_price) AS min_price,
               percentile_disc(0.5) WITHIN GROUP (ORDER BY e.unit_price) AS median_price
        FROM sales_est e
        WHERE e.house_id = t.house_id AND e.item_id = t.item_id AND e.variant = t.key
          AND e.at >= (t.day::timestamp AT TIME ZONE 'UTC')
          AND e.at < ((t.day + 1)::timestamp AT TIME ZONE 'UTC')
    ) so
), emptied AS (
    DELETE FROM item_daily x USING day t
    WHERE x.house_id = t.house_id AND x.day = t.d AND x.item_id = t.item_id
      AND x.variant = t.variant AND t.listed_n = 0 AND t.sold_n = 0
)
UPDATE item_daily x SET
    min_price = COALESCE(t.min_price, t.sold_min, x.min_price),
    median_price = COALESCE(t.median_price, t.sold_median, x.median_price),
    avg_quantity = COALESCE(t.avg_quantity, x.avg_quantity, 0),
    sold_qty = COALESCE(t.sold_qty, 0),
    sold_count = t.sold_n,
    median_sold_price = t.sold_median
FROM day t
WHERE x.house_id = t.house_id AND x.day = t.d AND x.item_id = t.item_id
  AND x.variant = t.variant AND (t.listed_n > 0 OR t.sold_n > 0);

ALTER TABLE listings ADD CONSTRAINT listings_variant_without_modifier
    CHECK (variant NOT LIKE '%m:%');
ALTER TABLE sales_est ADD CONSTRAINT sales_est_variant_without_modifier
    CHECK (variant NOT LIKE '%m:%');
ALTER TABLE item_stats ADD CONSTRAINT item_stats_variant_without_modifier
    CHECK (variant NOT LIKE '%m:%');
ALTER TABLE item_daily ADD CONSTRAINT item_daily_variant_without_modifier
    CHECK (variant NOT LIKE '%m:%');

ANALYZE listings, sales_est, item_stats, item_daily;
