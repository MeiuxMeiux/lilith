-- Intake v3 (DS-12): request-and-confirm mode. Additive only; every name starts "intake_".
-- A request asks for a date span; the owner holds, accepts or declines it. No price needed.
-- details = the form's optional fields as a JSON object (kind, venue, city, guests, ...).
-- hold_until_ms = 0 unless held; override_ok = the owner accepted an overlap on purpose.
CREATE TABLE IF NOT EXISTS intake_requests (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL,
    name TEXT NOT NULL,
    details TEXT NOT NULL,
    source TEXT NOT NULL,
    flagged INTEGER NOT NULL CHECK (flagged IN (0, 1)),
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    day TEXT NOT NULL,
    tz TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN
        ('new', 'held', 'accepted', 'declined', 'cancelled', 'expired', 'spam')),
    hold_until_ms INTEGER NOT NULL DEFAULT 0,
    override_ok INTEGER NOT NULL DEFAULT 0 CHECK (override_ok IN (0, 1)),
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL,
    CHECK (end_ms > start_ms)
);
CREATE INDEX IF NOT EXISTS intake_requests_email ON intake_requests (email, status, created_ms);
CREATE INDEX IF NOT EXISTS intake_requests_status ON intake_requests (status, start_ms);
CREATE INDEX IF NOT EXISTS intake_requests_span ON intake_requests (end_ms, start_ms);
CREATE INDEX IF NOT EXISTS intake_requests_day ON intake_requests (day, status);
-- One row per action, in the same transaction. This log is also the outbox other
-- plugins read by seq (accept -> event, calendar entry, mail), with no dependency.
CREATE TABLE IF NOT EXISTS intake_request_log (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    request_id TEXT NOT NULL REFERENCES intake_requests (id),
    action TEXT NOT NULL,
    from_s TEXT,
    to_s TEXT NOT NULL,
    actor TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    override_ok INTEGER NOT NULL DEFAULT 0 CHECK (override_ok IN (0, 1)),
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS intake_request_log_request ON intake_request_log (request_id, seq);
-- Double booking is refused in the database too: moving into held or accepted over a
-- live hold, an accepted request or a booked slot aborts unless override_ok is set.
CREATE TRIGGER IF NOT EXISTS intake_requests_no_overlap BEFORE UPDATE OF status ON intake_requests
WHEN NEW.status IN ('held', 'accepted') AND NEW.override_ok = 0 AND (
  EXISTS (SELECT 1 FROM intake_requests r
          WHERE r.id <> NEW.id AND r.start_ms < NEW.end_ms AND NEW.start_ms < r.end_ms
            AND (r.status = 'accepted'
                 OR (r.status = 'held' AND r.hold_until_ms > NEW.updated_ms)))
  OR EXISTS (SELECT 1 FROM intake_bookings b
             WHERE b.start_ms < NEW.end_ms AND NEW.start_ms < b.end_ms))
BEGIN SELECT RAISE(ABORT, 'intake request overlaps a held or accepted date'); END;
CREATE TRIGGER IF NOT EXISTS intake_requests_status_only BEFORE UPDATE ON intake_requests
WHEN NEW.id IS NOT OLD.id OR NEW.email IS NOT OLD.email OR NEW.name IS NOT OLD.name
  OR NEW.details IS NOT OLD.details OR NEW.source IS NOT OLD.source
  OR NEW.flagged IS NOT OLD.flagged OR NEW.start_ms IS NOT OLD.start_ms
  OR NEW.end_ms IS NOT OLD.end_ms OR NEW.day IS NOT OLD.day OR NEW.tz IS NOT OLD.tz
  OR NEW.created_ms IS NOT OLD.created_ms
BEGIN SELECT RAISE(ABORT, 'only a request status, hold or override may change'); END;
CREATE TRIGGER IF NOT EXISTS intake_requests_no_delete BEFORE DELETE ON intake_requests
BEGIN SELECT RAISE(ABORT, 'intake requests are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS intake_request_log_no_update BEFORE UPDATE ON intake_request_log
BEGIN SELECT RAISE(ABORT, 'intake_request_log is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_request_log_no_delete BEFORE DELETE ON intake_request_log
BEGIN SELECT RAISE(ABORT, 'intake_request_log is append-only'); END;
