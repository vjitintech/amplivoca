-- T23: public brand profile, manual document checklist, 4-monthly re-checks.
ALTER TABLE organisation
  ADD COLUMN about          TEXT NOT NULL DEFAULT '',
  ADD COLUMN website        TEXT,
  ADD COLUMN city           TEXT,
  ADD COLUMN founded_year   INT CHECK (founded_year BETWEEN 1800 AND 2100),
  ADD COLUMN contact_email  TEXT,
  ADD COLUMN verified_at    TIMESTAMPTZ,
  ADD COLUMN next_check_on  DATE;

CREATE TABLE verification_item (
    org_id       UUID NOT NULL REFERENCES organisation(id),
    item         TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','verified','not_provided','not_applicable')),
    note         TEXT,                       -- private to reviewers
    reviewed_by  UUID REFERENCES account(id),
    reviewed_at  TIMESTAMPTZ,
    PRIMARY KEY (org_id, item)
);
ALTER TABLE verification_item ENABLE ROW LEVEL SECURITY;
CREATE INDEX organisation_next_check_idx ON organisation(next_check_on);
