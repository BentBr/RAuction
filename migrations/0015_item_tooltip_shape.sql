-- `shape` is the shape version of the stored body (`rauction_domain::TOOLTIP_SHAPE`). Rows
-- stored before the column existed read as version 0, so the next tooltip pass fetches them
-- again; a body of an older version is never served.
-- `downgrade_to` and `downgrade_seen_at` remember that a re-check found something worse than
-- the stored tooltip ('classic' or 'nothing'): the stored body stays until the same worse
-- result is seen again at the next check after the retry period.
ALTER TABLE item_tooltips
    ADD COLUMN shape smallint NOT NULL DEFAULT 0,
    ADD COLUMN downgrade_to text CHECK (downgrade_to IN ('classic', 'nothing')),
    ADD COLUMN downgrade_seen_at timestamptz,
    ADD CONSTRAINT item_tooltips_downgrade_pair
        CHECK ((downgrade_to IS NULL) = (downgrade_seen_at IS NULL));
