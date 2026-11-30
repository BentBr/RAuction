-- The read queries take the days of one house in a window (sold estimate over
-- the last days, deal reference prices). The primary key starts with the item,
-- so this index answers the window without reading every day of the house.
CREATE INDEX item_daily_house_day ON item_daily (house_id, day);
