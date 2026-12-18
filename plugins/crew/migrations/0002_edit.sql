-- BURN-DOUBLE-A2-07: edit, archive and restore members; rules changes. Additive only:
-- nothing is deleted, every change keeps the old values in a log.
-- archived_ms: NULL = active; set = archived then (not assignable, not counted).
ALTER TABLE crew_members ADD COLUMN archived_ms INTEGER;

-- The member row as it was before each edit, archive or restore, and who changed it.
CREATE TABLE crew_member_log (
  member TEXT NOT NULL, action TEXT NOT NULL, name TEXT NOT NULL, tier TEXT NOT NULL,
  phone TEXT NOT NULL, archived_ms INTEGER, by TEXT NOT NULL, at_ms INTEGER NOT NULL);

-- A settings value as it was before a rules change, and who changed it.
CREATE TABLE crew_config_log (
  key TEXT NOT NULL, value TEXT NOT NULL, by TEXT NOT NULL, at_ms INTEGER NOT NULL);
