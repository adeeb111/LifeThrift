-- Scheduled entries (IDEA-009): a "this time only" postpone remembers the usual date,
-- so the next one is counted from there.
ALTER TABLE obligation ADD COLUMN orig_due TEXT;
