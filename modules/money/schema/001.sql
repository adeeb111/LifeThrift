-- LifeThrift schema: money module v1. Amounts are INTEGER minor units + TEXT currency.

CREATE TABLE txn (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES account(id),
  posted_on TEXT NOT NULL,
  amount_minor INTEGER NOT NULL,
  currency TEXT NOT NULL,
  counterparty TEXT,
  memo TEXT,
  category_id TEXT REFERENCES category(id),
  status TEXT NOT NULL DEFAULT 'posted' CHECK (status IN ('pending','posted','void')),
  transfer_group TEXT,
  refund_of TEXT REFERENCES txn(id),
  source_kind TEXT NOT NULL,
  source_ref TEXT,
  fingerprint TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE INDEX txn_account_date ON txn(account_id, posted_on);
CREATE INDEX txn_fingerprint ON txn(fingerprint);
CREATE INDEX txn_transfer ON txn(transfer_group);

CREATE TABLE budget (
  id TEXT PRIMARY KEY,
  category_id TEXT NOT NULL REFERENCES category(id),
  month TEXT NOT NULL,
  target_minor INTEGER NOT NULL,
  currency TEXT NOT NULL,
  rollover INTEGER NOT NULL DEFAULT 0,
  UNIQUE (category_id, month)
);
