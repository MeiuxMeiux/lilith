-- Mail v8 (notify): per-user notification switches and a done-log. Additive only.
-- A user with no row for (kind, channel) gets the role default (code, not data).
-- `at_min` is a send time in minutes after local midnight (digest), NULL = default.
CREATE TABLE IF NOT EXISTS mail_notify_prefs (
    user_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    channel TEXT NOT NULL,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    at_min INTEGER CHECK (at_min IS NULL OR (at_min >= 0 AND at_min < 1440)),
    updated_ms INTEGER NOT NULL,
    PRIMARY KEY (user_id, kind, channel)
);
CREATE TRIGGER IF NOT EXISTS mail_notify_prefs_keep BEFORE DELETE ON mail_notify_prefs
BEGIN SELECT RAISE(ABORT, 'mail notify prefs are never deleted') WHERE OLD.user_id IS NOT NULL; END;
-- One row per notification decision (sent or skipped), keyed like the outbox row.
-- outbox_id is NULL when nothing was queued (switched off, empty digest, superseded).
CREATE TABLE IF NOT EXISTS mail_notify_log (
    id INTEGER PRIMARY KEY,
    idem_key TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    user_id TEXT NOT NULL,
    outbox_id INTEGER REFERENCES mail_outbox (id),
    skipped TEXT,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_notify_log_user ON mail_notify_log (user_id, created_ms);
CREATE TRIGGER IF NOT EXISTS mail_notify_log_keep BEFORE DELETE ON mail_notify_log
BEGIN SELECT RAISE(ABORT, 'mail notify log is never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS mail_notify_log_frozen BEFORE UPDATE ON mail_notify_log
BEGIN SELECT RAISE(ABORT, 'mail notify log is append-only'); END;
-- The weekly progress note: written by the owner, sent by the app. One per week.
CREATE TABLE IF NOT EXISTS mail_notify_notes (
    id INTEGER PRIMARY KEY,
    week TEXT NOT NULL UNIQUE,
    author TEXT NOT NULL,
    body TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS mail_notify_notes_keep BEFORE DELETE ON mail_notify_notes
BEGIN SELECT RAISE(ABORT, 'mail notify notes are never deleted') WHERE OLD.id IS NOT NULL; END;
