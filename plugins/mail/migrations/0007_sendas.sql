-- Mail v7 (send-as): forward targets that must verify before anything is sent to them,
-- a log of forwards made (one per message and target), and an append-only log of
-- test-mode changes (who, which key, when; never the values). Additive only.
CREATE TABLE IF NOT EXISTS mail_forwards (
    id INTEGER PRIMARY KEY,
    address_id INTEGER NOT NULL REFERENCES mail_addresses (id),
    target TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    verified_ms INTEGER,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_ms INTEGER NOT NULL,
    UNIQUE (address_id, target)
);
CREATE TRIGGER IF NOT EXISTS mail_forwards_keep BEFORE DELETE ON mail_forwards
BEGIN SELECT RAISE(ABORT, 'mail forwards are never deleted') WHERE OLD.id IS NOT NULL; END;
-- One row per (inbound message, forward target): the forwarding job's done-marker.
-- outbox_id is NULL when the loop guard or hourly cap skipped it (reason says why).
CREATE TABLE IF NOT EXISTS mail_forward_log (
    id INTEGER PRIMARY KEY,
    message_id INTEGER NOT NULL REFERENCES mail_messages (id),
    forward_id INTEGER NOT NULL REFERENCES mail_forwards (id),
    thread_id INTEGER NOT NULL REFERENCES mail_threads (id),
    outbox_id INTEGER REFERENCES mail_outbox (id),
    skipped TEXT,
    created_ms INTEGER NOT NULL,
    UNIQUE (message_id, forward_id)
);
CREATE INDEX IF NOT EXISTS mail_forward_log_thread ON mail_forward_log (thread_id, created_ms);
CREATE TRIGGER IF NOT EXISTS mail_forward_log_keep BEFORE DELETE ON mail_forward_log
BEGIN SELECT RAISE(ABORT, 'mail forward log is never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TABLE IF NOT EXISTS mail_settings_log (
    id INTEGER PRIMARY KEY,
    actor TEXT NOT NULL,
    key TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS mail_settings_log_keep BEFORE DELETE ON mail_settings_log
BEGIN SELECT RAISE(ABORT, 'mail settings log is never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS mail_settings_log_frozen BEFORE UPDATE ON mail_settings_log
BEGIN SELECT RAISE(ABORT, 'mail settings log is append-only'); END;
