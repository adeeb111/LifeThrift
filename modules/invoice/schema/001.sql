-- Invoices and quotes (IDEA-002). Written from scratch for LifeThrift (GPL-3.0-or-later).
-- A profile is who issues the paper: your own work, or a customer's business you bill for.
-- Each profile has its own clients, its own numbers and its own records.
CREATE TABLE inv_profile (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('own','customer')),
  address TEXT,
  tax_id TEXT,
  currency TEXT NOT NULL,
  prefix TEXT NOT NULL DEFAULT '',
  -- Days to pay, printed on every invoice (CRA wants payment terms on invoices of $500 or more).
  terms_days INTEGER NOT NULL DEFAULT 30,
  -- The one device that numbers this business's papers, so two devices never pick the same number.
  numbered_on TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE inv_client (
  id TEXT PRIMARY KEY,
  profile_id TEXT NOT NULL REFERENCES inv_profile(id),
  name TEXT NOT NULL,
  email TEXT,
  address TEXT,
  archived INTEGER NOT NULL DEFAULT 0
);

-- quote, invoice or credit note. Drafts and templates can change; final ones can't.
CREATE TABLE inv_doc (
  id TEXT PRIMARY KEY,
  profile_id TEXT NOT NULL REFERENCES inv_profile(id),
  client_id TEXT NOT NULL REFERENCES inv_client(id),
  kind TEXT NOT NULL CHECK (kind IN ('quote','invoice','credit')),
  status TEXT NOT NULL CHECK (status IN ('draft','template','final')),
  number TEXT,
  issued_on TEXT,
  due_on TEXT,
  currency TEXT NOT NULL,
  notes TEXT,
  -- The quote, invoice or template this came from (no foreign key, so a template or draft
  -- that made others can still be deleted).
  from_doc TEXT,
  recurrence TEXT,
  next_on TEXT,
  subtotal_minor INTEGER NOT NULL DEFAULT 0,
  tax_minor INTEGER NOT NULL DEFAULT 0,
  total_minor INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX inv_doc_number ON inv_doc(profile_id, kind, number) WHERE number IS NOT NULL;

CREATE TABLE inv_line (
  doc_id TEXT NOT NULL REFERENCES inv_doc(id),
  seq INTEGER NOT NULL,
  description TEXT NOT NULL,
  qty TEXT NOT NULL,
  unit_minor INTEGER NOT NULL,
  tax_bp INTEGER NOT NULL,
  net_minor INTEGER NOT NULL,
  tax_minor INTEGER NOT NULL,
  PRIMARY KEY (doc_id, seq)
);

-- Next number per profile and kind. Taken only when a draft becomes final, inside
-- the same write, so numbers have no gaps and never repeat.
CREATE TABLE inv_counter (
  profile_id TEXT NOT NULL REFERENCES inv_profile(id),
  kind TEXT NOT NULL,
  next INTEGER NOT NULL,
  PRIMARY KEY (profile_id, kind)
);

CREATE TABLE inv_payment (
  id TEXT PRIMARY KEY,
  doc_id TEXT NOT NULL REFERENCES inv_doc(id),
  paid_on TEXT NOT NULL,
  amount_minor INTEGER NOT NULL,
  txn_id TEXT UNIQUE,
  created_at TEXT NOT NULL
);

-- Final papers are fixed: no edits, no deletes, lines included.
CREATE TRIGGER inv_doc_final_fixed BEFORE UPDATE ON inv_doc WHEN OLD.status = 'final'
BEGIN SELECT RAISE(ABORT, 'a final invoice, quote or credit note can''t change'); END;
CREATE TRIGGER inv_doc_final_kept BEFORE DELETE ON inv_doc WHEN OLD.status = 'final'
BEGIN SELECT RAISE(ABORT, 'a final invoice, quote or credit note can''t be deleted'); END;
CREATE TRIGGER inv_line_final_fixed BEFORE UPDATE ON inv_line WHEN (SELECT status FROM inv_doc WHERE id = OLD.doc_id) = 'final'
BEGIN SELECT RAISE(ABORT, 'a final invoice can''t change'); END;
CREATE TRIGGER inv_line_final_kept BEFORE DELETE ON inv_line WHEN (SELECT status FROM inv_doc WHERE id = OLD.doc_id) = 'final'
BEGIN SELECT RAISE(ABORT, 'a final invoice can''t change'); END;
CREATE TRIGGER inv_line_final_add BEFORE INSERT ON inv_line WHEN (SELECT status FROM inv_doc WHERE id = NEW.doc_id) = 'final'
BEGIN SELECT RAISE(ABORT, 'a final invoice can''t change'); END;
