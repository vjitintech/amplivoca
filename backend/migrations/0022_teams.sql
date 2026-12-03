-- T43: team accounts. A brand's owner invites teammates (or an agency) by phone with a role; one person can
-- work for several brands and switch between them.
CREATE TABLE team_member (
    id           UUID PRIMARY KEY,
    org_profile  UUID NOT NULL REFERENCES role_profile(id),
    phone        TEXT NOT NULL,
    account_id   UUID REFERENCES account(id),
    role         TEXT NOT NULL CHECK (role IN ('admin','manager','viewer')),
    status       TEXT NOT NULL DEFAULT 'invited' CHECK (status IN ('invited','active','declined','removed')),
    invited_by   UUID NOT NULL REFERENCES account(id),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    accepted_at  TIMESTAMPTZ,
    UNIQUE (org_profile, phone)
);
CREATE INDEX team_member_account_idx ON team_member(account_id) WHERE status = 'active';
CREATE INDEX team_member_phone_idx ON team_member(phone) WHERE status = 'invited';
ALTER TABLE team_member ENABLE ROW LEVEL SECURITY;
