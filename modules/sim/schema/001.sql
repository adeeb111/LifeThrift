-- Numbers that change in the real world (inflation, mortgage rates, returns,
-- CPP/OAS amounts). The person checks and types them; every calculation reads
-- them from here, and each remembers when it was last checked.
CREATE TABLE assumption (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  checked_on TEXT
);
