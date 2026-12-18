-- Household (DD-02). Dependents never sign in; sealed columns hold vault ciphertext only.
CREATE TABLE household_dependents (
    id            TEXT PRIMARY KEY,
    guardian_user TEXT NOT NULL,
    display_name  TEXT NOT NULL,
    birth_year    INTEGER NOT NULL,
    has_allergy   INTEGER NOT NULL DEFAULT 0,
    dietary       TEXT NOT NULL DEFAULT '',          -- comma-separated tags (flags, not detail)
    notes_sealed  BLOB,                              -- medical/allergy/dietary detail, sealed
    photo_key     TEXT,                              -- private object key
    photo_consent_by TEXT,
    photo_consent_at INTEGER,
    created       INTEGER NOT NULL,
    updated       INTEGER NOT NULL,
    purged_at     INTEGER
);
CREATE INDEX household_dependents_guardian ON household_dependents (guardian_user);

CREATE TABLE household_contacts (
    id            TEXT PRIMARY KEY,
    guardian_user TEXT NOT NULL,
    name          TEXT NOT NULL,
    phone         TEXT NOT NULL,
    relation      TEXT NOT NULL,
    created       INTEGER NOT NULL,
    removed_at    INTEGER
);
CREATE INDEX household_contacts_guardian ON household_contacts (guardian_user);

CREATE TABLE household_pickups (
    id            TEXT PRIMARY KEY,
    guardian_user TEXT NOT NULL,
    name          TEXT NOT NULL,
    relation      TEXT NOT NULL,
    code_hash     TEXT NOT NULL,                     -- keyed MAC of the code; never the code
    photo_key     TEXT,
    active        INTEGER NOT NULL DEFAULT 1,
    created       INTEGER NOT NULL,
    updated       INTEGER NOT NULL,
    purged_at     INTEGER
);
CREATE INDEX household_pickups_guardian ON household_pickups (guardian_user);

-- General profile audit: every view or change of profile data, sealed reads with a reason.
CREATE TABLE household_access_log (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    at       INTEGER NOT NULL,
    actor    TEXT NOT NULL,
    subject  TEXT NOT NULL,                          -- guardian user or dependent id
    action   TEXT NOT NULL,
    kind     TEXT NOT NULL CHECK (kind IN ('view', 'change')),
    reason   TEXT NOT NULL DEFAULT ''
);
CREATE INDEX household_access_log_subject ON household_access_log (subject, at);
CREATE TRIGGER household_access_log_no_update BEFORE UPDATE ON household_access_log
BEGIN SELECT RAISE(ABORT, 'access log is insert-only'); END;
CREATE TRIGGER household_access_log_no_delete BEFORE DELETE ON household_access_log
BEGIN SELECT RAISE(ABORT, 'access log is insert-only'); END;

-- Failed pickup-code tries per staff actor (rate limit window).
CREATE TABLE household_code_fails (
    actor TEXT NOT NULL,
    at    INTEGER NOT NULL
);
CREATE INDEX household_code_fails_actor ON household_code_fails (actor, at);

CREATE TABLE household_settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE household_delete_requests (
    id            TEXT PRIMARY KEY,
    guardian_user TEXT NOT NULL,
    at            INTEGER NOT NULL,
    done_at       INTEGER
);
