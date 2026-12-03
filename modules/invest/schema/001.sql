-- LifeThrift schema: invest module v1. Amounts are INTEGER minor units + TEXT currency.

CREATE TABLE security (
  id TEXT PRIMARY KEY,
  symbol TEXT NOT NULL,
  exchange TEXT NOT NULL,
  name TEXT,
  currency TEXT NOT NULL,
  year_low_minor INTEGER,
  year_high_minor INTEGER,
  info_at TEXT,
  UNIQUE (symbol, exchange)
);

CREATE TABLE trade (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES account(id),
  security_id TEXT NOT NULL REFERENCES security(id),
  traded_on TEXT NOT NULL,
  action TEXT NOT NULL CHECK (action IN ('buy','sell','dividend','reinvest','split','return_of_capital','fee')),
  quantity TEXT NOT NULL,
  price_minor INTEGER NOT NULL,
  fees_minor INTEGER NOT NULL DEFAULT 0,
  currency TEXT NOT NULL,
  fx_rate TEXT,
  source_ref TEXT
);

CREATE TABLE quote (
  security_id TEXT NOT NULL REFERENCES security(id),
  quoted_at TEXT NOT NULL,
  price_minor INTEGER NOT NULL,
  currency TEXT NOT NULL,
  source TEXT NOT NULL,
  -- day change in basis points (1.25% = 125), when the service gave one
  change_bp INTEGER,
  PRIMARY KEY (security_id, quoted_at)
);

-- Stock watchers: follow a symbol without owning it.
CREATE TABLE watch_item (
  id TEXT PRIMARY KEY,
  security_id TEXT NOT NULL UNIQUE REFERENCES security(id),
  note TEXT,
  position INTEGER NOT NULL DEFAULT 0,
  added_at TEXT NOT NULL
);

CREATE TABLE security_event (
  id TEXT PRIMARY KEY,
  security_id TEXT NOT NULL REFERENCES security(id),
  kind TEXT NOT NULL CHECK (kind IN ('earnings','dividend','split')),
  on_date TEXT NOT NULL,
  detail TEXT,
  source TEXT NOT NULL,
  UNIQUE (security_id, kind, on_date)
);
