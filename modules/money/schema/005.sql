-- Who a bank line was really for, learned from elsewhere (an Interac e-Transfer email).
-- The bank's own text stays untouched in txn.counterparty.
CREATE TABLE txn_party (
  txn_id TEXT PRIMARY KEY REFERENCES txn(id),
  name TEXT NOT NULL,
  source TEXT NOT NULL
);
