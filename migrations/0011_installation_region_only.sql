-- An installation serves a region and scans every configured ruleset, so the ruleset
-- is no longer stored. Databases that stored one keep the value, which nothing reads.
ALTER TABLE installation ALTER COLUMN ruleset_id DROP NOT NULL;
