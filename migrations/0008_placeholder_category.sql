-- Placeholders for items no source knows sat in class 0 (Consumable); -1 is
-- outside every real category.
UPDATE items SET class_id = -1, subclass_id = -1
WHERE name = '' AND lookup_failed_at IS NOT NULL;
