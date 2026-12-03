-- Your own names for receipt items ("organic chicken thighs" -> "chicken thighs").
CREATE TABLE item_alias (
  from_name TEXT PRIMARY KEY,
  to_name TEXT NOT NULL
);
