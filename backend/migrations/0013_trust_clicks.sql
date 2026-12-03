-- T31: de-duplicated, bot-filtered link clicks (visitors stored only as a salted, daily-rotating hash).
CREATE TABLE deal_click (
    deal_id  UUID NOT NULL REFERENCES deal(id),
    visitor  TEXT NOT NULL,
    at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX deal_click_lookup_idx ON deal_click(deal_id, visitor, at);
ALTER TABLE deal_tracking ADD COLUMN filtered BIGINT NOT NULL DEFAULT 0;
ALTER TABLE deal_click ENABLE ROW LEVEL SECURITY;
