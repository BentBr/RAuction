-- The catalogue looks up which items have an active listing. An index on the item
-- alone, restricted to active listings, answers that from the index without
-- reading the table or the ended listings.
CREATE INDEX listings_active_item ON listings (item_id) WHERE ended_at IS NULL;
