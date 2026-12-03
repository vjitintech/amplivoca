-- T33: structured studies on Pulse campaigns (brand lift first); participants are split into groups at enrolment.
ALTER TABLE campaign ADD COLUMN study JSONB;
ALTER TABLE participation ADD COLUMN arm TEXT CHECK (arm IN ('exposed','control'));
CREATE INDEX participation_arm_idx ON participation(campaign_id, arm) WHERE arm IS NOT NULL;
