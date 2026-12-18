-- Dantalion v4 (review G1). Additive only: the per-token staging caps count rows by
-- `staged_by` (backlog and the last minute) on every ingest.
CREATE INDEX IF NOT EXISTS dantalion_staging_by ON dantalion_staging (staged_by, staged_at);
