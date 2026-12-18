-- Intake v5 (BK-08): reminders. Additive only; every name starts "intake_".
-- One row per notice handed to the mailer: a reminder `hours` before the start, or the
-- "your hold ran out" notice (hours 0). The UNIQUE key makes a second claim a no-op, so a
-- restarted job never mails twice. What is due is derived from the requests; this table
-- only says what went out. Append-only.
CREATE TABLE IF NOT EXISTS intake_reminders (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    request_id TEXT NOT NULL REFERENCES intake_requests (id),
    kind TEXT NOT NULL CHECK (kind IN ('remind', 'expired')),
    hours INTEGER NOT NULL DEFAULT 0,
    at_ms INTEGER NOT NULL,
    UNIQUE (request_id, kind, hours)
);
CREATE TRIGGER IF NOT EXISTS intake_reminders_no_update BEFORE UPDATE ON intake_reminders
BEGIN SELECT RAISE(ABORT, 'intake_reminders is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_reminders_no_delete BEFORE DELETE ON intake_reminders
BEGIN SELECT RAISE(ABORT, 'intake_reminders is append-only'); END;
