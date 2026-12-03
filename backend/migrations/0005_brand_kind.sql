-- What best describes a brand (separate from its legal entity type).
ALTER TABLE organisation ADD COLUMN brand_kind TEXT NOT NULL DEFAULT 'company'
    CHECK (brand_kind IN ('company','startup','small_business','solo_professional','ngo','agency'));
