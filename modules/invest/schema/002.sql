-- Target mix for rebalancing: percent of the portfolio per symbol, in basis points.
CREATE TABLE alloc_target (
  symbol TEXT PRIMARY KEY,
  pct_bp INTEGER NOT NULL CHECK (pct_bp BETWEEN 0 AND 10000)
);
