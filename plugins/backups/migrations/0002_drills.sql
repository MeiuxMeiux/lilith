-- Backups v2 (O5-09). Additive only; every table and index starts with "backups_".
-- Per-table row counts of each snapshot, written before upload: a run is 'ok' only
-- if its counts were recorded. Restore drills compare against these.
CREATE TABLE IF NOT EXISTS backups_run_counts (
    run_id TEXT NOT NULL,
    tbl TEXT NOT NULL,
    rows INTEGER NOT NULL,
    PRIMARY KEY (run_id, tbl)
);
-- One row per finished drill, inserted once with its final status, never updated
-- or deleted. path is the NEW restored file (left in place under the drills root).
CREATE TABLE IF NOT EXISTS backups_drills (
    id TEXT PRIMARY KEY NOT NULL,
    run_id TEXT,
    started_at INTEGER NOT NULL,
    finished_at INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('drill_ok', 'drill_failed')),
    path TEXT,
    error TEXT
);
CREATE INDEX IF NOT EXISTS backups_drills_status ON backups_drills (status, finished_at);
