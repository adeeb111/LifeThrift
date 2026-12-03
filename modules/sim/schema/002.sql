-- Saved "what if" life plans: a name and a list of events (JSON).
CREATE TABLE scenario (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  events_json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
