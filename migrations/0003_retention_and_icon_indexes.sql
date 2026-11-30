-- Indexes for the daily prune (retention windows) and for the icon backlog
-- query (`items_missing_icon` looks items up in listings and item_daily).
CREATE INDEX listings_ended_at ON listings (ended_at) WHERE ended_at IS NOT NULL;
CREATE INDEX item_stats_at ON item_stats (at);
CREATE INDEX sales_est_at ON sales_est (at);
CREATE INDEX scans_started_at ON scans (started_at);
CREATE INDEX listings_item ON listings (item_id);
CREATE INDEX item_daily_item ON item_daily (item_id);
