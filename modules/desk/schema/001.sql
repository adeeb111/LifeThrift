-- Notes and tasks (IDEA-003, IDEA-012, IDEA-013). Inside the encrypted vault like everything else.
CREATE TABLE note (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  folder TEXT NOT NULL DEFAULT '',
  pinned INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0
);

-- Earlier versions of a note. Saves within a few minutes of each other fold into one.
CREATE TABLE note_version (
  note_id TEXT NOT NULL REFERENCES note(id),
  version INTEGER NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  saved_at TEXT NOT NULL,
  PRIMARY KEY (note_id, version)
);

-- One table of tasks; the list, the board and the calendar are views of it.
CREATE TABLE task (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  notes TEXT,
  status TEXT NOT NULL CHECK (status IN ('todo','doing','done')),
  due_on TEXT,
  position INTEGER NOT NULL DEFAULT 0,
  note_id TEXT REFERENCES note(id),
  created_at TEXT NOT NULL,
  done_at TEXT,
  updated_at TEXT NOT NULL DEFAULT '',
  deleted INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX task_status ON task(status, position);
