-- Small images (profile photos, brand logos) stored in the database, resized in the browser.
CREATE TABLE media (
    id            UUID PRIMARY KEY,
    owner_account UUID NOT NULL REFERENCES account(id),
    kind          TEXT NOT NULL CHECK (kind IN ('avatar','logo')),
    mime          TEXT NOT NULL CHECK (mime IN ('image/jpeg','image/png','image/webp')),
    bytes         BYTEA NOT NULL,
    sha256        TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX media_owner_idx ON media(owner_account);
ALTER TABLE account ADD COLUMN avatar_media UUID REFERENCES media(id);
ALTER TABLE organisation ADD COLUMN logo_media UUID REFERENCES media(id);
ALTER TABLE media ENABLE ROW LEVEL SECURITY;
