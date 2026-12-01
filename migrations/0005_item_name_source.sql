-- Where an item's name came from. Items that the Forever catalogue does not know
-- are named through the fallback namespace and checked again periodically; every
-- other item carries its name from the catalogue. The source was not recorded
-- before, so rows that exist already are 'catalogue'.
ALTER TABLE items
    ADD COLUMN name_source text NOT NULL DEFAULT 'catalogue'
        CHECK (name_source IN ('catalogue', 'fallback')),
    ADD COLUMN name_checked_at timestamptz;

-- The re-check picks fallback-named items by the time of their last check.
CREATE INDEX items_name_recheck ON items (name_checked_at) WHERE name_source = 'fallback';
