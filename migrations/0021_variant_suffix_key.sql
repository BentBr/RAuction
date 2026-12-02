-- A variant is what the game's auction house lists as one entry: one item with one suffix. The
-- key used to carry the auction's modifiers as well (`b:12719;m:28=5249`, `m:28=7566`), but the
-- only modifier the auctions carry is type 28, a content tuning (scaling) id, and the game shows
-- auctions that differ only in it as one item. The key is now the sorted bonus list ids alone
-- (`b:12719`, empty for the plain item), as `Variant::from_bonus_lists` builds it.
--
-- This migration rewrites every stored key to that form and merges the rows that then share a
-- key. `listings` and `sales_est` are rows per auction (keyed by house and auction, and by `id`),
-- so their keys are only rewritten. `item_stats` (per scan) and `item_daily` (per day) hold one
-- row per key, so the rows of one scan or day that collapse onto one key become one row:
--   min_price          the least of the minima
--   median_price       the median of the rows' medians weighted by quantity (`quantity`,
--                      `avg_quantity`); the lower median as `percentile_disc(0.5)` takes it. The
--                      true median of the merged listings is not stored anywhere, so for the
--                      merged rows of the past this is an approximation; new rows are exact.
--   quantity, listing_count, avg_quantity, sold_qty, sold_count   the sums
--   median_sold_price  the rows' sold medians weighted by `sold_qty` (null when none has one)
--   house_id, at       the same in every merged row
-- Each table is rewritten in one set-based statement: the rows of the groups that have a key with
-- a modifier are deleted and their merged rows inserted, nothing row by row.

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
           sum(g.quantity) OVER (PARTITION BY g.scan_id, g.item_id, g.key
                                 ORDER BY g.median_price ROWS UNBOUNDED PRECEDING) AS running,
           sum(g.quantity) OVER (PARTITION BY g.scan_id, g.item_id, g.key) AS total
    FROM gone g
)
INSERT INTO item_stats (scan_id, house_id, item_id, variant, min_price, median_price, quantity,
                        listing_count, at)
SELECT scan_id, min(house_id), item_id, key, min(min_price),
       min(median_price) FILTER (WHERE running * 2 >= total),
       sum(quantity)::int8, sum(listing_count)::int4, min(at)
FROM ranked
GROUP BY scan_id, item_id, key;

WITH touched AS (
    SELECT DISTINCT house_id, item_id, day, variant_suffix_key(variant) AS key
    FROM item_daily
    WHERE variant LIKE '%m:%'
), gone AS (
    DELETE FROM item_daily d
    USING touched t
    WHERE d.house_id = t.house_id AND d.item_id = t.item_id AND d.day = t.day
      AND (d.variant = t.key OR (d.variant LIKE '%m:%' AND variant_suffix_key(d.variant) = t.key))
    RETURNING d.house_id, d.day, d.item_id, t.key, d.min_price, d.median_price, d.avg_quantity,
              d.sold_qty, d.sold_count, d.median_sold_price
), ranked AS (
    SELECT g.*,
           sum(g.avg_quantity) OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key
                                     ORDER BY g.median_price ROWS UNBOUNDED PRECEDING) AS running,
           sum(g.avg_quantity) OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key) AS total,
           sum(g.sold_qty) FILTER (WHERE g.median_sold_price IS NOT NULL)
               OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key
                     ORDER BY g.median_sold_price NULLS LAST ROWS UNBOUNDED PRECEDING)
               AS sold_running,
           sum(g.sold_qty) FILTER (WHERE g.median_sold_price IS NOT NULL)
               OVER (PARTITION BY g.house_id, g.item_id, g.day, g.key) AS sold_total
    FROM gone g
)
INSERT INTO item_daily (house_id, day, item_id, variant, min_price, median_price, avg_quantity,
                        sold_qty, sold_count, median_sold_price)
SELECT house_id, day, item_id, key, min(min_price),
       min(median_price) FILTER (WHERE running * 2 >= total),
       sum(avg_quantity)::int8, sum(sold_qty)::int8, sum(sold_count)::int4,
       min(median_sold_price) FILTER (WHERE median_sold_price IS NOT NULL
                                        AND sold_running * 2 >= sold_total)
FROM ranked
GROUP BY house_id, item_id, day, key;
