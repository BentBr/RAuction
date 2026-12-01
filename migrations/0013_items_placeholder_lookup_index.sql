-- The catalogue picks placeholder rows whose last failed lookup is old enough to retry
-- (`WHERE name = '' AND lookup_failed_at < $1`) in every batch. Placeholders are few, so a
-- partial index on them replaces a sequential scan of the whole catalogue.
CREATE INDEX items_placeholder_lookup_failed ON items (lookup_failed_at) WHERE name = '';
