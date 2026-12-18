-- Backups v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and
-- index starts with "backups_". Later changes go in new numbered files.
-- One row per attempt, never deleted. size/sha256 describe the uploaded ciphertext;
-- a row is 'ok' only after the upload returned success.
CREATE TABLE IF NOT EXISTS backups_runs (
    id TEXT PRIMARY KEY NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    status TEXT NOT NULL DEFAULT 'running'
        CHECK (status IN ('running', 'ok', 'failed')),
    size INTEGER,
    sha256 TEXT,
    object_key TEXT,
    error TEXT
);
CREATE INDEX IF NOT EXISTS backups_runs_started ON backups_runs (started_at);
CREATE INDEX IF NOT EXISTS backups_runs_status ON backups_runs (status, started_at);
