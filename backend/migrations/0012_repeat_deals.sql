-- T28: repeat hires carry their own (lower) fee and a title; links back to the earlier deal.
ALTER TABLE deal
  ADD COLUMN fee_bps   INT CHECK (fee_bps BETWEEN 0 AND 3000),
  ADD COLUMN title     TEXT,
  ADD COLUMN rehire_of UUID REFERENCES deal(id);
