-- Household profiles (DD-36): staff-only notes, tags, private files and a history timeline
-- on a guardian (member id) or a kid (dependent id). Additive; every view or change of
-- these rows also lands in household_access_log.
CREATE TABLE household_notes (
    id           TEXT PRIMARY KEY,
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('guardian', 'kid')),
    subject      TEXT NOT NULL,
    body         TEXT NOT NULL,
    author       TEXT NOT NULL,
    at           INTEGER NOT NULL,
    pinned       INTEGER NOT NULL DEFAULT 0,
    updated      INTEGER NOT NULL
);
CREATE INDEX household_notes_subject ON household_notes (subject_kind, subject, at);

CREATE TABLE household_tags (
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('guardian', 'kid')),
    subject      TEXT NOT NULL,
    tag          TEXT NOT NULL,
    at           INTEGER NOT NULL,
    PRIMARY KEY (subject_kind, subject, tag)
);

-- Private files: object_key points into the private object store (never public media).
CREATE TABLE household_files (
    id           TEXT PRIMARY KEY,
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('guardian', 'kid')),
    subject      TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('photo', 'id', 'doc')),
    name         TEXT NOT NULL,
    size         INTEGER NOT NULL,
    object_key   TEXT,
    by_user      TEXT NOT NULL,
    at           INTEGER NOT NULL,
    purged_at    INTEGER
);
CREATE INDEX household_files_subject ON household_files (subject_kind, subject, at);
CREATE INDEX household_files_key ON household_files (object_key);

-- History other modules append to; insert-only.
CREATE TABLE household_timeline (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('guardian', 'kid')),
    subject      TEXT NOT NULL,
    type         TEXT NOT NULL CHECK (type IN ('booking', 'payment', 'check', 'message', 'note',
                                               'checkin', 'checkout', 'incident')),
    text         TEXT NOT NULL,
    by_user      TEXT NOT NULL,
    at           INTEGER NOT NULL
);
CREATE INDEX household_timeline_subject ON household_timeline (subject_kind, subject, at);
CREATE TRIGGER household_timeline_no_update BEFORE UPDATE ON household_timeline
BEGIN SELECT RAISE(ABORT, 'timeline is insert-only'); END;
CREATE TRIGGER household_timeline_no_delete BEFORE DELETE ON household_timeline
BEGIN SELECT RAISE(ABORT, 'timeline is insert-only'); END;
