-- T35: risky-claim pre-check on drafts, and post-live checks that sponsored posts stay up for the agreed days.
ALTER TABLE content_draft ADD COLUMN claims JSONB NOT NULL DEFAULT '[]';
ALTER TABLE content_draft ADD COLUMN claims_ack BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE live_post (
    id          UUID PRIMARY KEY,
    deal_id     UUID NOT NULL REFERENCES deal(id),
    url         TEXT NOT NULL,
    caption     TEXT NOT NULL,
    posted_on   DATE NOT NULL,
    keep_days   INT NOT NULL CHECK (keep_days BETWEEN 1 AND 365),
    status      TEXT NOT NULL DEFAULT 'live' CHECK (status IN ('live','kept_up','taken_down')),
    claims      JSONB NOT NULL DEFAULT '[]',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (deal_id, url)
);
CREATE TABLE live_post_check (
    id          UUID PRIMARY KEY,
    post_id     UUID NOT NULL REFERENCES live_post(id),
    still_up    BOOLEAN NOT NULL,
    note        TEXT NOT NULL DEFAULT '',
    checked_by  UUID NOT NULL REFERENCES role_profile(id),
    checked_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX live_post_deal_idx ON live_post(deal_id);
CREATE INDEX live_post_check_post_idx ON live_post_check(post_id);
ALTER TABLE live_post ENABLE ROW LEVEL SECURITY;
ALTER TABLE live_post_check ENABLE ROW LEVEL SECURITY;
