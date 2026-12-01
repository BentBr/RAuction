-- A lookup of one item that failed, by pass (`name`: items without a catalogue row or a
-- placeholder, `recheck`: names from the fallback namespace, `icon`, `tooltip`). The passes
-- list the items they have never failed on first, then the oldest failure, and the most recently
-- failed last, so a few items that fail every time cannot keep the ones behind them from being
-- served. A success deletes the row, and the daily prune removes rows older than the discovery
-- window. No foreign key: the name pass fails on items that have no catalogue row yet.
CREATE TABLE lookup_failures (
    item_id   integer     NOT NULL,
    kind      text        NOT NULL CHECK (kind IN ('name', 'recheck', 'icon', 'tooltip')),
    failed_at timestamptz NOT NULL,
    PRIMARY KEY (item_id, kind)
);
