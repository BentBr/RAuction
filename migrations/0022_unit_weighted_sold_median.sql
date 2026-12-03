-- The day's median sold price (`item_daily.median_sold_price`) is weighted by units: the lowest
-- sold unit price at or below which at least half of the day's sold units went. Until now every
-- sale row counted once whatever its quantity, so one unit sold high weighed as much as a stack
-- of two hundred sold low.
--
-- The scan writer builds the column that way from now on. This statement rebuilds it for the
-- stored days whose sales are all still there: the remaining `sales_est` rows of the day must
-- add up to the row's `sold_count` and `sold_qty`. A day the prune has taken sales from keeps
-- its value. A row of a day without statistics took the sold median as its median price, and
-- takes the new one.
WITH ranked AS (
    SELECT e.house_id, e.item_id, e.variant, (e.at AT TIME ZONE 'UTC')::date AS day,
           e.unit_price, e.quantity,
           sum(e.quantity) OVER (PARTITION BY e.house_id, e.item_id, e.variant,
                                              (e.at AT TIME ZONE 'UTC')::date
                                 ORDER BY e.unit_price) AS run,
           sum(e.quantity) OVER (PARTITION BY e.house_id, e.item_id, e.variant,
                                              (e.at AT TIME ZONE 'UTC')::date) AS total
    FROM sales_est e
), median AS (
    SELECT house_id, item_id, variant, day, count(*) AS n, sum(quantity) AS qty,
           min(unit_price) FILTER (WHERE 2 * run >= total) AS price
    FROM ranked
    GROUP BY house_id, item_id, variant, day
)
UPDATE item_daily d
SET median_sold_price = m.price,
    median_price = CASE WHEN d.avg_quantity = 0 AND d.median_price = d.median_sold_price
                        THEN m.price ELSE d.median_price END
FROM median m
WHERE d.house_id = m.house_id AND d.item_id = m.item_id AND d.variant = m.variant
  AND d.day = m.day AND d.sold_count = m.n AND d.sold_qty = m.qty
  AND d.median_sold_price IS DISTINCT FROM m.price;
