-- Every estimated sale now records the auction it came from and why it was
-- recorded, so a sale that turns out to be phantom can be retracted.
--   decrease: the quantity of a still-listed auction dropped (real, kept)
--   vanished: the auction disappeared inside its time-left guarantee (retracted
--             when the same auction shows up again)
-- Rows written before this migration have no auction and count as decreases.
ALTER TABLE sales_est
    ADD COLUMN auction_id bigint,
    ADD COLUMN cause text NOT NULL DEFAULT 'decrease' CHECK (cause IN ('decrease', 'vanished'));

CREATE INDEX sales_est_auction ON sales_est (house_id, auction_id);
