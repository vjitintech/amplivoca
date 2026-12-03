-- T27: content drafts reviewed by the brand before posting.
CREATE TABLE content_draft (
    id            UUID PRIMARY KEY,
    deal_id       UUID NOT NULL REFERENCES deal(id),
    version       INT NOT NULL,
    caption       TEXT NOT NULL,
    preview_url   TEXT,
    disclosure    TEXT NOT NULL CHECK (disclosure IN ('ok','late','missing')),
    status        TEXT NOT NULL DEFAULT 'in_review' CHECK (status IN ('in_review','changes_requested','approved')),
    reviewer_note TEXT,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at    TIMESTAMPTZ,
    UNIQUE (deal_id, version)
);
ALTER TABLE content_draft ENABLE ROW LEVEL SECURITY;
