-- One row per statement/export you import: where the numbers came from, which
-- dates it covers, and whether its balances add up. Drives the coverage strip
-- and lets any transaction be traced back to its file.
CREATE TABLE import_batch (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES account(id),
  source_kind TEXT NOT NULL,
  document_id TEXT,
  file_name TEXT,
  period_start TEXT,
  period_end TEXT,
  opening_minor INTEGER,
  closing_minor INTEGER,
  adds_up INTEGER,
  first_day TEXT,
  last_day TEXT,
  row_count INTEGER NOT NULL,
  inserted INTEGER NOT NULL,
  imported_at TEXT NOT NULL
);
CREATE INDEX import_batch_account ON import_batch(account_id, period_end);
