-- Deleting a scan (or a scan's sales) looks sales up by scan; without this index
-- every such lookup scans the whole table.
CREATE INDEX sales_est_scan ON sales_est (scan_id);
