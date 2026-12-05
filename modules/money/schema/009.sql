-- Savings goals (IDEA-010) measured by the real balance of the accounts you point
-- them at, not by money set aside on paper. One account counts toward one goal.
CREATE TABLE goal (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  target_minor INTEGER NOT NULL,
  currency TEXT NOT NULL,
  by_date TEXT,
  created_at TEXT NOT NULL
);
CREATE TABLE goal_account (
  goal_id TEXT NOT NULL REFERENCES goal(id),
  account_id TEXT NOT NULL UNIQUE REFERENCES account(id),
  PRIMARY KEY (goal_id, account_id)
);
