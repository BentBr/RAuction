-- Initial schema. All timestamps are timestamptz, all prices are bigint copper.

-- One installation = one region and one ruleset. A single row, enforced by the
-- primary key on a boolean that can only be true.
CREATE TABLE installation (
    only_row   boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    region     text    NOT NULL,
    ruleset_id integer NOT NULL
);

-- A market is one auction house of the ruleset.
CREATE TABLE markets (
    house_id               integer PRIMARY KEY,
    name                   text    NOT NULL,
    items_checked_at       timestamptz,
    items_modified_at      timestamptz,
    commodities_checked_at timestamptz,
    commodities_modified_at timestamptz
);

CREATE TABLE scans (
    id                 bigserial   PRIMARY KEY,
    house_id           integer     NOT NULL,
    kind               text        NOT NULL CHECK (kind IN ('items', 'commodities')),
    started_at         timestamptz NOT NULL,
    source_modified_at timestamptz,
    listing_count      integer     NOT NULL DEFAULT 0 CHECK (listing_count >= 0),
    skipped_count      integer     NOT NULL DEFAULT 0 CHECK (skipped_count >= 0),
    status             text        NOT NULL CHECK (status IN ('ok', 'failed', 'rejected')),
    error              text
);

-- A source snapshot is stored at most once per house and kind.
CREATE UNIQUE INDEX scans_ok_unique
    ON scans (house_id, kind, source_modified_at)
    WHERE status = 'ok';

CREATE INDEX scans_house_started ON scans (house_id, started_at DESC);

CREATE TABLE listings (
    house_id      integer     NOT NULL,
    auction_id    bigint      NOT NULL,
    kind          text        NOT NULL CHECK (kind IN ('items', 'commodities')),
    item_id       integer     NOT NULL,
    variant       text        NOT NULL DEFAULT '',
    quantity      integer     NOT NULL CHECK (quantity >= 0),
    unit_price    bigint      NOT NULL CHECK (unit_price >= 0),
    bid           bigint      CHECK (bid IS NULL OR bid >= 0),
    time_left     text        NOT NULL CHECK (time_left IN ('SHORT', 'MEDIUM', 'LONG', 'VERY_LONG')),
    first_seen_at timestamptz NOT NULL,
    last_seen_at  timestamptz NOT NULL,
    ended_at      timestamptz,
    outcome       text        CHECK (outcome IN ('sold_est', 'unknown')),
    PRIMARY KEY (house_id, auction_id)
);

CREATE INDEX listings_active
    ON listings (house_id, item_id, variant, unit_price)
    WHERE ended_at IS NULL;

CREATE TABLE sales_est (
    id         bigserial   PRIMARY KEY,
    scan_id    bigint      NOT NULL REFERENCES scans (id) ON DELETE CASCADE,
    house_id   integer     NOT NULL,
    item_id    integer     NOT NULL,
    variant    text        NOT NULL DEFAULT '',
    quantity   integer     NOT NULL CHECK (quantity >= 0),
    unit_price bigint      NOT NULL CHECK (unit_price >= 0),
    at         timestamptz NOT NULL
);

CREATE INDEX sales_est_key ON sales_est (house_id, item_id, variant, at);

CREATE TABLE item_stats (
    scan_id       bigint      NOT NULL REFERENCES scans (id) ON DELETE CASCADE,
    house_id      integer     NOT NULL,
    item_id       integer     NOT NULL,
    variant       text        NOT NULL DEFAULT '',
    min_price     bigint      NOT NULL CHECK (min_price >= 0),
    median_price  bigint      NOT NULL CHECK (median_price >= 0),
    quantity      bigint      NOT NULL CHECK (quantity >= 0),
    listing_count integer     NOT NULL CHECK (listing_count >= 0),
    at            timestamptz NOT NULL,
    PRIMARY KEY (scan_id, item_id, variant)
);

CREATE INDEX item_stats_key ON item_stats (house_id, item_id, variant, at);

CREATE TABLE item_daily (
    house_id          integer NOT NULL,
    day               date    NOT NULL,
    item_id           integer NOT NULL,
    variant           text    NOT NULL DEFAULT '',
    min_price         bigint  NOT NULL CHECK (min_price >= 0),
    median_price      bigint  NOT NULL CHECK (median_price >= 0),
    avg_quantity      bigint  NOT NULL CHECK (avg_quantity >= 0),
    sold_qty          bigint  NOT NULL DEFAULT 0 CHECK (sold_qty >= 0),
    sold_count        integer NOT NULL DEFAULT 0 CHECK (sold_count >= 0),
    median_sold_price bigint  CHECK (median_sold_price IS NULL OR median_sold_price >= 0),
    PRIMARY KEY (house_id, item_id, variant, day)
);

CREATE TABLE item_classes (
    id   integer PRIMARY KEY,
    name text    NOT NULL
);

CREATE TABLE item_subclasses (
    class_id integer NOT NULL REFERENCES item_classes (id) ON DELETE CASCADE,
    id       integer NOT NULL,
    name     text    NOT NULL,
    PRIMARY KEY (class_id, id)
);

CREATE TABLE items (
    id             integer     PRIMARY KEY,
    name           text        NOT NULL,
    quality        text        NOT NULL,
    class_id       integer     NOT NULL,
    subclass_id    integer     NOT NULL,
    level          integer     NOT NULL,
    required_level integer     NOT NULL,
    media_id       integer,
    icon_url       text,
    synced_at      timestamptz NOT NULL
);

CREATE INDEX items_name_lower ON items (lower(name) text_pattern_ops);
