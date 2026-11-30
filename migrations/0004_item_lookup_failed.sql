-- An item that auctions list but no catalogue source knows gets a placeholder row
-- (empty name). The time of the last failed lookup keeps it from being asked for
-- again before the retry period is over; a successful upsert clears it.
ALTER TABLE items ADD COLUMN lookup_failed_at timestamptz;
