-- T36: in-app notification centre.
CREATE TABLE notification (
    id          UUID PRIMARY KEY,
    profile_id  UUID NOT NULL REFERENCES role_profile(id),
    kind        TEXT NOT NULL,
    title       TEXT NOT NULL,
    body        TEXT NOT NULL DEFAULT '',
    link        TEXT,
    read_at     TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX notification_inbox_idx ON notification(profile_id, created_at DESC);
CREATE INDEX notification_unread_idx ON notification(profile_id) WHERE read_at IS NULL;
ALTER TABLE notification ENABLE ROW LEVEL SECURITY;
