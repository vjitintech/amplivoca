-- T22: every social platform, official brand links, and bio-code ownership checks.
ALTER TABLE social_account DROP CONSTRAINT social_account_platform_check;
ALTER TABLE social_account ADD CONSTRAINT social_account_platform_check CHECK (platform IN (
  'instagram','youtube','linkedin','x','facebook','threads','snapchat','sharechat','moj','josh','pinterest',
  'telegram','whatsapp_channel','podcast','blog','twitch','reddit','other'));
ALTER TABLE social_account
  ADD COLUMN verify_code    TEXT,
  ADD COLUMN ownership      TEXT NOT NULL DEFAULT 'unverified'
      CHECK (ownership IN ('unverified','code_issued','pending_review','verified','failed')),
  ADD COLUMN ownership_note TEXT,
  ADD COLUMN ownership_at   TIMESTAMPTZ;

CREATE TABLE brand_link (
    id             UUID PRIMARY KEY,
    org_id         UUID NOT NULL REFERENCES organisation(id),
    kind           TEXT NOT NULL CHECK (kind IN ('website','linkedin','instagram','facebook','x','youtube',
                    'google_business','crunchbase','tracxn','indiamart','justdial','other')),
    url            TEXT NOT NULL,
    verify_code    TEXT,
    ownership      TEXT NOT NULL DEFAULT 'unverified'
        CHECK (ownership IN ('unverified','code_issued','pending_review','verified','failed')),
    ownership_note TEXT,
    ownership_at   TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (org_id, url)
);
CREATE INDEX brand_link_org_idx ON brand_link(org_id);
CREATE INDEX social_account_ownership_idx ON social_account(ownership) WHERE ownership = 'pending_review';
CREATE INDEX brand_link_ownership_idx ON brand_link(ownership) WHERE ownership = 'pending_review';
ALTER TABLE brand_link ENABLE ROW LEVEL SECURITY;
