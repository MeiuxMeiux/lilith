-- Backups v3 (O5-09b). Additive only; every table and trigger starts with "backups_".
-- One row per owner-approved switch of the live database file, never updated or
-- deleted (triggers). The newest row is this database's view of the active file; the
-- host boots from the append-only pointer file (the new database lacks these rows).
CREATE TABLE IF NOT EXISTS backups_switches (
    id TEXT PRIMARY KEY NOT NULL,
    at INTEGER NOT NULL,
    actor TEXT NOT NULL,
    old_path TEXT NOT NULL,
    old_sha256 TEXT NOT NULL,
    new_path TEXT NOT NULL,
    new_sha256 TEXT NOT NULL,
    verified TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS backups_switches_no_update BEFORE UPDATE ON backups_switches
BEGIN SELECT RAISE(ABORT, 'backups_switches is append-only'); END;
CREATE TRIGGER IF NOT EXISTS backups_switches_no_delete BEFORE DELETE ON backups_switches
BEGIN SELECT RAISE(ABORT, 'backups_switches is append-only'); END;
