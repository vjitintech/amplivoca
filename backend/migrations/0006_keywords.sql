-- Free keywords written by brands (briefs) and creators (creator_profile.tags).
ALTER TABLE brief ADD COLUMN keywords TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE brief ALTER COLUMN category SET DEFAULT 'general';
