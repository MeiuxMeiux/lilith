-- Backups v4 (BETA-E2E-02a). Additive only; every table and trigger starts with "backups_".
-- The owner's age identity, entered in the backups panel after a step-up, kept only as
-- vault-sealed ciphertext (seal:age-identity). recipient is the public age1... key runs
-- seal to; last4 is the last four characters of the secret (the panel shows only those).
-- Rows are never updated or deleted (triggers): the newest row is the current key.
CREATE TABLE IF NOT EXISTS backups_keys (
    id TEXT PRIMARY KEY NOT NULL,
    at INTEGER NOT NULL,
    actor TEXT NOT NULL,
    recipient TEXT NOT NULL,
    last4 TEXT NOT NULL,
    sealed BLOB NOT NULL
);
CREATE TRIGGER IF NOT EXISTS backups_keys_no_update BEFORE UPDATE ON backups_keys
BEGIN SELECT RAISE(ABORT, 'backups_keys is append-only'); END;
CREATE TRIGGER IF NOT EXISTS backups_keys_no_delete BEFORE DELETE ON backups_keys
BEGIN SELECT RAISE(ABORT, 'backups_keys is append-only'); END;
