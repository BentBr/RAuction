-- What a vendor pays for one unit of the item of the tooltip row `t`, in copper (all columns
-- null when the item has no row): NULL when it is not known (no row, a row without a tooltip,
-- a body of an older shape than `wanted_shape` or one that is no object), 0 when the tooltip
-- has no sell price (vendors do not buy the item), else the tooltip's `sell_price`. The
-- auction house deposit is a share of this price. A single side-effect-free SELECT, so the
-- planner inlines it into the calling query.
CREATE FUNCTION item_vendor_price(t item_tooltips, wanted_shape smallint) RETURNS bigint
LANGUAGE sql STABLE AS $$
    SELECT CASE
        WHEN t.body IS NULL OR t.shape < wanted_shape OR jsonb_typeof(t.body) <> 'object'
            THEN NULL
        WHEN jsonb_typeof(t.body -> 'sell_price') = 'number'
            THEN least(greatest((t.body ->> 'sell_price')::numeric, 0),
                       9223372036854775807)::bigint
        ELSE 0
    END
$$;
