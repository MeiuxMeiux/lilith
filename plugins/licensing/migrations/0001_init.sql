-- Licensing v1. Additive only; every table and index starts with "licensing_".
-- Nothing is ever removed: leases and revocations are append-only rows.
-- License keys: only a hash of the human key is kept (the key is shown once).
CREATE TABLE IF NOT EXISTS licensing_keys (
    key_id TEXT PRIMARY KEY,
    key_hash BLOB NOT NULL UNIQUE,
    product TEXT NOT NULL,
    plan TEXT NOT NULL,
    seats INTEGER NOT NULL CHECK (seats > 0),
    expires INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
-- Leases: one row per issue or renewal; never updated.
CREATE TABLE IF NOT EXISTS licensing_leases (
    id INTEGER PRIMARY KEY,
    key_id TEXT NOT NULL REFERENCES licensing_keys (key_id),
    device TEXT NOT NULL,
    issued INTEGER NOT NULL,
    expires INTEGER NOT NULL,
    grace_days INTEGER NOT NULL,
    signer_id INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS licensing_leases_key ON licensing_leases (key_id, device);
-- Revocations: a revoked key is a new row here; the key row stays.
CREATE TABLE IF NOT EXISTS licensing_revocations (
    id INTEGER PRIMARY KEY,
    key_id TEXT NOT NULL REFERENCES licensing_keys (key_id),
    reason TEXT NOT NULL DEFAULT '',
    revoked_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS licensing_revocations_key ON licensing_revocations (key_id);
-- Signing keys: the private half only as a vault-sealed blob; newest row signs.
CREATE TABLE IF NOT EXISTS licensing_signers (
    id INTEGER PRIMARY KEY,
    public_key TEXT NOT NULL,
    sealed BLOB NOT NULL,
    created_at INTEGER NOT NULL
);
