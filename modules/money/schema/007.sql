-- Reconcile and lock (IDEA-008): an account's lines up to `through` matched a statement
-- balance and are now closed. Unlocking is its own recorded step.
CREATE TABLE period_lock (
  account_id TEXT PRIMARY KEY REFERENCES account(id),
  through TEXT NOT NULL,
  balance_minor INTEGER NOT NULL,
  currency TEXT NOT NULL,
  locked_at TEXT NOT NULL
);
