-- Your own names for merchants. Matched against statement text; always wins over the built-in table.
CREATE TABLE merchant_alias (
  id TEXT PRIMARY KEY,
  pattern TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  category_id TEXT REFERENCES category(id)
);
