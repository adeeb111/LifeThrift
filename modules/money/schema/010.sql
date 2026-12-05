-- Money sent home: the mid-market rate on the day of each transfer (typed by you, since the
-- Bank of Canada doesn't publish taka), and whether the fee came out separately.
ALTER TABLE remit_detail ADD COLUMN ref_rate TEXT;
ALTER TABLE remit_detail ADD COLUMN fee_separate INTEGER NOT NULL DEFAULT 0;
