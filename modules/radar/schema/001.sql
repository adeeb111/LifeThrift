-- LifeThrift schema: radar module v1. Amounts are INTEGER minor units + TEXT currency.

CREATE TABLE rule (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  spec_json TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  last_run TEXT,
  last_fired TEXT
);

CREATE TABLE alert (
  id TEXT PRIMARY KEY,
  rule_id TEXT REFERENCES rule(id),
  dedupe_key TEXT NOT NULL,
  title TEXT NOT NULL,
  detail TEXT,
  created_at TEXT NOT NULL,
  seen INTEGER NOT NULL DEFAULT 0,
  UNIQUE (dedupe_key)
);
