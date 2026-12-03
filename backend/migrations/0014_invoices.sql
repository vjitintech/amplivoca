-- T32: GST tax invoices for the platform fee (to the payer) and payout statements (to the payee).
CREATE TABLE invoice_seq (
    series TEXT PRIMARY KEY,           -- e.g. 'AMP:2026-27'
    last   BIGINT NOT NULL DEFAULT 0
);
CREATE TABLE invoice (
    id              UUID PRIMARY KEY,
    number          TEXT NOT NULL UNIQUE,
    kind            TEXT NOT NULL CHECK (kind IN ('tax_invoice','payout_statement')),
    profile_id      UUID NOT NULL REFERENCES role_profile(id),
    deal_id         UUID NOT NULL REFERENCES deal(id),
    milestone_id    UUID NOT NULL REFERENCES milestone(id),
    description     TEXT NOT NULL,
    work_value      BIGINT NOT NULL,   -- amount paid to the creator/lead for this milestone (paise)
    taxable         BIGINT NOT NULL,   -- platform fee (paise); 0 for payout statements
    cgst            BIGINT NOT NULL DEFAULT 0,
    sgst            BIGINT NOT NULL DEFAULT 0,
    igst            BIGINT NOT NULL DEFAULT 0,
    total           BIGINT NOT NULL,
    party_name      TEXT NOT NULL,
    party_gstin     TEXT,
    place_of_supply TEXT,
    issued_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (milestone_id, kind)
);
CREATE INDEX invoice_profile_idx ON invoice(profile_id, issued_at DESC);
ALTER TABLE invoice ENABLE ROW LEVEL SECURITY;
ALTER TABLE invoice_seq ENABLE ROW LEVEL SECURITY;
