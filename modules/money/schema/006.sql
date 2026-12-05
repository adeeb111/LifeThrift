-- One bank line split across categories (IDEA-006). Parts add up to the line exactly;
-- the line itself is never changed, so a re-import (same fingerprint) keeps its parts.
CREATE TABLE txn_split (
  txn_id TEXT NOT NULL REFERENCES txn(id),
  seq INTEGER NOT NULL,
  category_id TEXT REFERENCES category(id),
  amount_minor INTEGER NOT NULL,
  memo TEXT,
  PRIMARY KEY (txn_id, seq)
);

-- What reports read: a split line as its parts, any other line as itself.
CREATE VIEW txn_line AS
  SELECT t.id, t.account_id, t.posted_on, t.amount_minor, t.currency, t.counterparty, t.memo, t.category_id,
         t.status, t.transfer_group, t.refund_of, 0 AS part
    FROM txn t WHERE NOT EXISTS (SELECT 1 FROM txn_split s WHERE s.txn_id = t.id)
  UNION ALL
  SELECT t.id, t.account_id, t.posted_on, s.amount_minor, t.currency, t.counterparty, COALESCE(s.memo, t.memo), s.category_id,
         t.status, t.transfer_group, t.refund_of, s.seq
    FROM txn t JOIN txn_split s ON s.txn_id = t.id;
