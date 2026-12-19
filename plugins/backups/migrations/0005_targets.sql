-- Backups v5 (HEARTH-08). Additive only; every table and trigger starts with "backups_".
-- Where runs go: 'bucket' (the host's backups bucket) or 'folder' (a local directory the
-- owner picked after a step-up: a USB disk, a second disk, a synced folder). Rows are
-- never updated or deleted (triggers); the newest row is the current target, none = bucket.
CREATE TABLE IF NOT EXISTS backups_targets (
    id TEXT PRIMARY KEY NOT NULL,
    at INTEGER NOT NULL,
    actor TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('bucket', 'folder')),
    path TEXT NOT NULL DEFAULT ''
);
CREATE TRIGGER IF NOT EXISTS backups_targets_no_update BEFORE UPDATE ON backups_targets
BEGIN SELECT RAISE(ABORT, 'backups_targets is append-only'); END;
CREATE TRIGGER IF NOT EXISTS backups_targets_no_delete BEFORE DELETE ON backups_targets
BEGIN SELECT RAISE(ABORT, 'backups_targets is append-only'); END;
-- Where each sealed object was written, recorded before the write, so a restore reads
-- it back from the same place after the target changes. No row = the bucket (pre-v5).
CREATE TABLE IF NOT EXISTS backups_object_targets (
    object_key TEXT PRIMARY KEY NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('bucket', 'folder')),
    path TEXT NOT NULL DEFAULT ''
);
CREATE TRIGGER IF NOT EXISTS backups_object_targets_no_update BEFORE UPDATE ON backups_object_targets
BEGIN SELECT RAISE(ABORT, 'backups_object_targets is append-only'); END;
CREATE TRIGGER IF NOT EXISTS backups_object_targets_no_delete BEFORE DELETE ON backups_object_targets
BEGIN SELECT RAISE(ABORT, 'backups_object_targets is append-only'); END;
