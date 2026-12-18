-- Intake v7 (MSG-03): reply threads. Additive only; every name starts "intake_".
-- A text from a handset whose number matches a live request's phone joins that request's
-- thread. The number is not stored here (the request already holds what the guest typed;
-- the SMS plugin seals its own copy). Append-only: a thread is a record, never edited.
CREATE TABLE IF NOT EXISTS intake_thread (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    request_id TEXT NOT NULL REFERENCES intake_requests (id),
    dir TEXT NOT NULL CHECK (dir IN ('in', 'out')),
    channel TEXT NOT NULL CHECK (channel IN ('sms')),
    body TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS intake_thread_request ON intake_thread (request_id, seq);
CREATE TRIGGER IF NOT EXISTS intake_thread_no_update BEFORE UPDATE ON intake_thread
BEGIN SELECT RAISE(ABORT, 'intake_thread is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_thread_no_delete BEFORE DELETE ON intake_thread
BEGIN SELECT RAISE(ABORT, 'intake_thread is append-only'); END;
