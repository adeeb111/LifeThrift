-- Repeating charges you paused or cancelled (keyed by the cleaned merchant name),
-- so they leave the forecast and a charge after cancelling gets flagged.
CREATE TABLE recurring_state (
  merchant TEXT PRIMARY KEY,
  state TEXT NOT NULL CHECK (state IN ('active','paused','cancelled')),
  since TEXT NOT NULL
);

-- Money sent home: what actually arrived on the other side, so the real
-- exchange rate and cost of each transfer can be worked out.
CREATE TABLE remit_detail (
  txn_id TEXT PRIMARY KEY,
  received_minor INTEGER NOT NULL CHECK (received_minor > 0),
  received_currency TEXT NOT NULL,
  fee_minor INTEGER NOT NULL DEFAULT 0,
  recipient TEXT
);
