-- T41: offline QR placements (posters, counters, packs, events) — each has its own short link and scan count.
CREATE TABLE tracking_placement (
    id         UUID PRIMARY KEY,
    deal_id    UUID NOT NULL REFERENCES deal(id),
    slug       TEXT NOT NULL UNIQUE,
    label      TEXT NOT NULL,
    scans      BIGINT NOT NULL DEFAULT 0,
    filtered   BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (deal_id, label)
);
CREATE INDEX tracking_placement_deal_idx ON tracking_placement(deal_id);
ALTER TABLE tracking_placement ENABLE ROW LEVEL SECURITY;
