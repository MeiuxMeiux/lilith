-- Releases v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and
-- index starts with "releases_". Later changes go in new numbered files.
-- One row per published manifest. Never updated, never deleted.
CREATE TABLE IF NOT EXISTS releases_manifests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel TEXT NOT NULL CHECK (channel IN ('beta', 'stable')),
    version TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    created_by TEXT NOT NULL,
    UNIQUE (channel, version)
);
-- Per-target artifacts of one manifest; the file lives in storage under its sha256.
CREATE TABLE IF NOT EXISTS releases_artifacts (
    manifest_id INTEGER NOT NULL REFERENCES releases_manifests (id),
    os TEXT NOT NULL,
    arch TEXT NOT NULL,
    file_name TEXT NOT NULL,
    size INTEGER NOT NULL CHECK (size > 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    PRIMARY KEY (manifest_id, os, arch)
);
CREATE INDEX IF NOT EXISTS releases_artifacts_sha ON releases_artifacts (sha256);
-- Append-only pointer log: the newest row per channel is what the channel serves.
-- Rollback appends a row naming the previous manifest; nothing is rewritten.
CREATE TABLE IF NOT EXISTS releases_pointer (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    channel TEXT NOT NULL CHECK (channel IN ('beta', 'stable')),
    manifest_id INTEGER NOT NULL REFERENCES releases_manifests (id),
    at INTEGER NOT NULL,
    by TEXT NOT NULL,
    why TEXT NOT NULL CHECK (why IN ('publish', 'point', 'rollback'))
);
-- Beta codes: SHA-256 hex of the code only; revoke sets revoked_at, never deletes.
CREATE TABLE IF NOT EXISTS releases_codes (
    hash TEXT PRIMARY KEY CHECK (length(hash) = 64),
    label TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    revoked_at INTEGER
);
-- Short-lived download grants minted by a good code (SHA-256 hex of the grant).
CREATE TABLE IF NOT EXISTS releases_grants (
    hash TEXT PRIMARY KEY CHECK (length(hash) = 64),
    code_hash TEXT NOT NULL REFERENCES releases_codes (hash),
    expires_at INTEGER NOT NULL
);
