-- LifeThrift schema: capture module v1. Amounts are INTEGER minor units + TEXT currency.

CREATE TABLE document (
  id TEXT PRIMARY KEY,
  sha256 TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL,
  file_name TEXT,
  mime TEXT,
  bytes INTEGER NOT NULL,
  blob BLOB NOT NULL,
  imported_at TEXT NOT NULL
);

CREATE TABLE extraction (
  id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES document(id),
  parser TEXT NOT NULL,
  parser_version TEXT NOT NULL,
  fields_json TEXT NOT NULL,
  confidence REAL NOT NULL,
  review TEXT NOT NULL DEFAULT 'needs_review' CHECK (review IN ('needs_review','accepted','rejected')),
  created_at TEXT NOT NULL
);

CREATE TABLE receipt (
  id TEXT PRIMARY KEY,
  document_id TEXT REFERENCES document(id),
  merchant TEXT NOT NULL,
  purchased_on TEXT NOT NULL,
  currency TEXT NOT NULL,
  subtotal_minor INTEGER,
  tax_minor INTEGER,
  total_minor INTEGER NOT NULL,
  matched_txn TEXT REFERENCES txn(id),
  review TEXT NOT NULL DEFAULT 'needs_review'
);

CREATE TABLE receipt_line (
  id TEXT PRIMARY KEY,
  receipt_id TEXT NOT NULL REFERENCES receipt(id) ON DELETE CASCADE,
  raw_text TEXT NOT NULL,
  product TEXT,
  quantity TEXT NOT NULL DEFAULT '1',
  unit TEXT,
  unit_price_minor INTEGER,
  amount_minor INTEGER NOT NULL,
  discount_minor INTEGER NOT NULL DEFAULT 0,
  bbox TEXT
);
CREATE INDEX receipt_line_product ON receipt_line(product);

CREATE TABLE match_suggestion (
  id TEXT PRIMARY KEY,
  left_kind TEXT NOT NULL,
  left_id TEXT NOT NULL,
  right_kind TEXT NOT NULL,
  right_id TEXT NOT NULL,
  reason TEXT NOT NULL,
  score REAL NOT NULL,
  state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open','accepted','rejected')),
  UNIQUE (left_kind, left_id, right_kind, right_id)
);
