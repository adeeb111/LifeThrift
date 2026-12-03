-- LifeThrift schema: core module v1. Amounts are INTEGER minor units + TEXT currency.

CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE module_switch (module TEXT PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 1);

CREATE TABLE account (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  institution TEXT,
  kind TEXT NOT NULL CHECK (kind IN ('chequing','savings','credit_card','cash','loan','mortgage','line_of_credit','investment','tfsa','rrsp','fhsa','other_asset','other_liability')),
  currency TEXT NOT NULL,
  opening_minor INTEGER NOT NULL DEFAULT 0,
  opening_date TEXT NOT NULL,
  owner TEXT,
  archived INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE category (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  parent_id TEXT REFERENCES category(id),
  kind TEXT NOT NULL CHECK (kind IN ('income','expense','transfer'))
);

CREATE TABLE conflict (
  id TEXT PRIMARY KEY,
  module TEXT NOT NULL,
  entity TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  field TEXT NOT NULL,
  local_json TEXT NOT NULL,
  remote_json TEXT NOT NULL,
  remote_device TEXT NOT NULL,
  created_at TEXT NOT NULL,
  resolved INTEGER NOT NULL DEFAULT 0
);

-- Append-only. Every mutation lands here; sync replicates these.

CREATE TABLE audit_event (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id TEXT NOT NULL UNIQUE,
  device_id TEXT NOT NULL,
  lamport INTEGER NOT NULL,
  at TEXT NOT NULL,
  command TEXT NOT NULL,
  payload_json TEXT NOT NULL,
  source TEXT
);
CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit_event BEGIN SELECT RAISE(ABORT, 'audit is append-only'); END;
CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit_event BEGIN SELECT RAISE(ABORT, 'audit is append-only'); END;
