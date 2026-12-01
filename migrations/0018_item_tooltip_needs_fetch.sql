-- Whether the tooltip row `t` of an item (all columns null when the item has no row) is due to be
-- fetched: no row, a row without a tooltip older than `retry_before`, a body of an older shape
-- than `wanted_shape` or one that is no object of its own source, a worse result held since
-- before `retry_before`, or a Classic or Forever tooltip older than its bound. Both steps of the
-- candidate list (items never tried, then the failed ones) use it, so the rule is written once.
-- It is a single side-effect-free SELECT, so the planner inlines it into the calling query and
-- plans the conditions like any others; nothing here steers the order they are tested in.
CREATE FUNCTION item_tooltip_needs_fetch(
    t item_tooltips,
    retry_before timestamptz,
    classic_before timestamptz,
    forever_before timestamptz,
    wanted_shape smallint
) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT t.item_id IS NULL
        OR (t.body IS NOT NULL AND (t.shape < wanted_shape
            OR jsonb_typeof(t.body) <> 'object'
            OR t.body ->> 'source' IS DISTINCT FROM t.source))
        OR (t.body IS NULL AND t.fetched_at < retry_before)
        OR t.downgrade_seen_at < retry_before
        OR (t.downgrade_seen_at IS NULL
            AND ((t.source = 'classic' AND t.fetched_at < classic_before)
              OR (t.source = 'forever' AND t.fetched_at < forever_before)))
$$;
