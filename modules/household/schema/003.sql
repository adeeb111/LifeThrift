-- The day a monthly/quarterly/yearly date belongs on, so one short month
-- (Jan 31 -> Feb 28) doesn't pull every later date to the 28th.
ALTER TABLE obligation ADD COLUMN anchor_day INTEGER;
UPDATE obligation SET anchor_day = CAST(strftime('%d', due_on) AS INTEGER) WHERE anchor_day IS NULL;
