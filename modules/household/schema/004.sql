-- Scheduled entries (IDEA-009): a "this time only" postpone remembers the usual date,
-- so the next one is counted from there.
ALTER TABLE obligation ADD COLUMN orig_due TEXT;
-- Which spending category a bill belongs to, so "money you have" doesn't count it twice
-- when that category also has a budget.
ALTER TABLE obligation ADD COLUMN category_id TEXT;
