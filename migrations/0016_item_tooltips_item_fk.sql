-- A tooltip belongs to a catalogue row: clearing `items` leaves no orphans. Rows without an
-- item cannot be reached any more and are removed first.
DELETE FROM item_tooltips WHERE item_id NOT IN (SELECT id FROM items);
ALTER TABLE item_tooltips
    ADD CONSTRAINT item_tooltips_item_fk
        FOREIGN KEY (item_id) REFERENCES items (id) ON DELETE CASCADE;
