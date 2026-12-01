-- Blizzard lists fifteen numbered auction houses that are really five game rulesets
-- with one Alliance, one Horde and one Blackwater (neutral) house each. The scanner
-- sets both columns from its configuration; a house no configured set names has
-- neither.
ALTER TABLE markets
    ADD COLUMN ruleset text,
    ADD COLUMN faction text CHECK (faction IN ('alliance', 'horde', 'neutral'));

CREATE INDEX markets_ruleset ON markets (ruleset) WHERE ruleset IS NOT NULL;
