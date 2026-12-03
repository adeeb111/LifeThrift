-- Canadian registered-plan room and the tax-year checklist.
-- Starting points come from the person's Notice of Assessment or CRA My Account;
-- the app only tracks what happened since.
CREATE TABLE tax_room (
  plan TEXT NOT NULL CHECK (plan IN ('tfsa','rrsp','fhsa')),
  year INTEGER NOT NULL,
  room_minor INTEGER NOT NULL,
  -- RRSP only: "unused RRSP contributions" from the same notice.
  unused_minor INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL CHECK (source IN ('noa','cra','estimate')),
  entered_at TEXT NOT NULL,
  PRIMARY KEY (plan, year)
);

CREATE TABLE tax_flow (
  id TEXT PRIMARY KEY,
  plan TEXT NOT NULL CHECK (plan IN ('tfsa','rrsp','fhsa')),
  flow_on TEXT NOT NULL,
  amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
  kind TEXT NOT NULL CHECK (kind IN ('contribution','withdrawal','transfer_in','qualifying_withdrawal')),
  txn_id TEXT UNIQUE,
  note TEXT
);
CREATE INDEX tax_flow_plan ON tax_flow(plan, flow_on);

-- Bank lines the person said are not contributions, so we stop asking.
CREATE TABLE tax_flow_ignored (txn_id TEXT PRIMARY KEY);

CREATE TABLE tax_setting (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE tax_slip (
  year INTEGER NOT NULL,
  slip TEXT NOT NULL,
  issuer TEXT NOT NULL,
  received INTEGER NOT NULL DEFAULT 0,
  amount_minor INTEGER,
  PRIMARY KEY (year, slip, issuer)
);
