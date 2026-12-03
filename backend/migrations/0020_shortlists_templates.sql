-- T40: brands' saved creator shortlists and reusable contract templates.
CREATE TABLE shortlist (
    id            UUID PRIMARY KEY,
    owner_profile UUID NOT NULL REFERENCES role_profile(id),
    name          TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (owner_profile, name)
);
CREATE TABLE shortlist_item (
    shortlist_id    UUID NOT NULL REFERENCES shortlist(id) ON DELETE CASCADE,
    creator_profile UUID NOT NULL REFERENCES role_profile(id),
    note            TEXT NOT NULL DEFAULT '',
    added_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (shortlist_id, creator_profile)
);
CREATE TABLE contract_template (
    id               UUID PRIMARY KEY,
    owner_profile    UUID REFERENCES role_profile(id),   -- NULL = Amplivoca starter template
    name             TEXT NOT NULL,
    deliverables     TEXT NOT NULL,
    usage_rights     TEXT NOT NULL DEFAULT '',
    review_days      INT NOT NULL DEFAULT 5 CHECK (review_days BETWEEN 1 AND 14),
    revisions        INT NOT NULL DEFAULT 1 CHECK (revisions BETWEEN 0 AND 5),
    exclusivity_days INT NOT NULL DEFAULT 0 CHECK (exclusivity_days BETWEEN 0 AND 180),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX shortlist_owner_idx ON shortlist(owner_profile);
CREATE INDEX contract_template_owner_idx ON contract_template(owner_profile);
ALTER TABLE shortlist ENABLE ROW LEVEL SECURITY;
ALTER TABLE shortlist_item ENABLE ROW LEVEL SECURITY;
ALTER TABLE contract_template ENABLE ROW LEVEL SECURITY;
INSERT INTO contract_template (id, owner_profile, name, deliverables, usage_rights, review_days, revisions, exclusivity_days) VALUES
 ('00000000-0000-7000-8000-000000000001', NULL, 'Instagram reel package',
  '1 Instagram reel (30–60 s) + 2 stories with link sticker. "#ad" or "Paid partnership" label visible at the start. Draft shared for approval before posting. Post stays up at least 30 days.',
  'Brand may reshare on its own social accounts for 3 months with credit. No paid ads use without a new agreement.', 5, 1, 30),
 ('00000000-0000-7000-8000-000000000002', NULL, 'YouTube integration',
  '60–90 s integrated segment in a YouTube video, product shown in use, link and code in the description, "includes paid promotion" turned on. Draft or rough cut shared for approval.',
  'Brand may quote short clips (under 15 s) on its own channels for 6 months with credit.', 7, 2, 30),
 ('00000000-0000-7000-8000-000000000003', NULL, 'UGC for ads (no posting)',
  '3 short vertical videos (15–30 s) and 5 photos of the product in use, delivered as files. Not posted on the creator''s accounts.',
  'Brand may use the content in paid ads on Meta and YouTube for 6 months. Creator keeps portfolio rights.', 5, 2, 0)
ON CONFLICT DO NOTHING;
