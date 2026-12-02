-- 0002: participants may withdraw before submitting (privacy promise made at consent).
ALTER TABLE participation DROP CONSTRAINT participation_status_check;
ALTER TABLE participation ADD CONSTRAINT participation_status_check
    CHECK (status IN ('enrolled','consented','submitted','verified','rejected','paid','flagged','withdrawn'));
