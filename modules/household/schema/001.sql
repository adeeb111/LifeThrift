-- LifeThrift schema: household module v1. Amounts are INTEGER minor units + TEXT currency.

CREATE TABLE asset (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL,
  owner TEXT,
  currency TEXT NOT NULL,
  details_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE valuation (
  id TEXT PRIMARY KEY,
  asset_id TEXT NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  valued_on TEXT NOT NULL,
  value_minor INTEGER NOT NULL,
  source TEXT NOT NULL
);

CREATE TABLE obligation (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  kind TEXT NOT NULL,
  due_on TEXT NOT NULL,
  recurrence TEXT,
  amount_minor INTEGER,
  currency TEXT,
  linked_asset TEXT REFERENCES asset(id),
  document_id TEXT REFERENCES document(id),
  source_clause TEXT,
  done INTEGER NOT NULL DEFAULT 0
);
