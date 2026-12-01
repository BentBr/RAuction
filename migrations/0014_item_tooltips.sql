-- The in-game style tooltip of an item, as our own JSON (`rauction_domain::Tooltip`).
-- A row without a body records that the item was looked up and has no tooltip; it is
-- looked up again after the retry period. `source` repeats the body's source so the
-- re-check queries need no JSON access.
CREATE TABLE item_tooltips (
    item_id    integer     PRIMARY KEY,
    source     text        CHECK (source IN ('forever', 'classic')),
    body       jsonb,
    fetched_at timestamptz NOT NULL,
    CHECK ((source IS NULL) = (body IS NULL))
);
