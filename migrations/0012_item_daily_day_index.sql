-- Retention deletes `item_daily` rows by day alone (`WHERE day < $1 ORDER BY day`).
-- The primary key starts with the house and `item_daily_house_day` needs the house
-- too, so neither serves that statement.
CREATE INDEX item_daily_day ON item_daily (day);
