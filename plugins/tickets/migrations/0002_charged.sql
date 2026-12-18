-- SEC-T3: bytes a screenshot charges to the shared quota (original + width variants).
-- Additive; rows from before this migration keep 0 and are counted by `bytes`.
ALTER TABLE tickets_attachments ADD COLUMN charged INTEGER NOT NULL DEFAULT 0;
