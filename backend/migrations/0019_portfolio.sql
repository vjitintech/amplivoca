-- T39: public creator portfolio pages and featured live posts.
ALTER TABLE creator_profile ADD COLUMN share_slug TEXT UNIQUE CHECK (share_slug ~ '^[a-z0-9][a-z0-9-]{2,29}$');
ALTER TABLE creator_profile ADD COLUMN share_enabled BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE live_post ADD COLUMN featured BOOLEAN NOT NULL DEFAULT false;
