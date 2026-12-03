-- T25: a tracked link and promo code per deal; clicks counted; brands record sales.
CREATE TABLE deal_tracking (
    deal_id         UUID PRIMARY KEY REFERENCES deal(id),
    slug            TEXT NOT NULL UNIQUE,
    destination_url TEXT NOT NULL,
    promo_code      TEXT NOT NULL UNIQUE,
    clicks          BIGINT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE deal_sale (
    id          UUID PRIMARY KEY,
    deal_id     UUID NOT NULL REFERENCES deal(id),
    recorded_by UUID NOT NULL REFERENCES account(id),
    orders      INT NOT NULL CHECK (orders >= 0),
    revenue     BIGINT NOT NULL CHECK (revenue >= 0),   -- paise
    period_on   DATE NOT NULL DEFAULT current_date,
    note        TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX deal_sale_deal_idx ON deal_sale(deal_id);
ALTER TABLE deal_tracking ENABLE ROW LEVEL SECURITY;
ALTER TABLE deal_sale ENABLE ROW LEVEL SECURITY;
