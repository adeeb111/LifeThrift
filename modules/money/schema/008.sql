-- Rules you can see (IDEA-007): checked top to bottom, first match wins.
CREATE TABLE txn_rule (
  id TEXT PRIMARY KEY,
  position INTEGER NOT NULL,
  field TEXT NOT NULL CHECK (field IN ('payee','memo')),
  op TEXT NOT NULL CHECK (op IN ('contains','is','starts')),
  value TEXT NOT NULL,
  min_minor INTEGER,
  max_minor INTEGER,
  account_id TEXT REFERENCES account(id),
  set_category TEXT REFERENCES category(id),
  set_payee TEXT,
  enabled INTEGER NOT NULL DEFAULT 1
);

-- Each time a rule is run on past lines, what it changed, so it can be undone.
CREATE TABLE txn_rule_run (
  id TEXT PRIMARY KEY,
  rule_id TEXT NOT NULL,
  at TEXT NOT NULL,
  changed INTEGER NOT NULL,
  undone INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE txn_rule_change (
  run_id TEXT NOT NULL REFERENCES txn_rule_run(id),
  txn_id TEXT NOT NULL,
  old_category TEXT,
  old_party TEXT,
  old_party_source TEXT,
  -- What the rule set, so undo only touches lines nobody has changed since.
  new_category TEXT,
  new_party TEXT,
  PRIMARY KEY (run_id, txn_id)
);
