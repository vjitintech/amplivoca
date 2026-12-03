-- T34: proof of use (receipt or photo) for Pulse participants. Proof images are private to the participant,
-- the campaign lead and the brand.
ALTER TABLE media DROP CONSTRAINT media_kind_check;
ALTER TABLE media ADD CONSTRAINT media_kind_check CHECK (kind IN ('avatar','logo','proof'));
ALTER TABLE campaign ADD COLUMN proof_required TEXT CHECK (proof_required IN ('receipt','photo'));
ALTER TABLE participation ADD COLUMN proof_media UUID REFERENCES media(id);
ALTER TABLE participation ADD COLUMN proof_reused BOOLEAN NOT NULL DEFAULT false;
