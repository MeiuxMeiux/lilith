-- Intake v1 (W5-07a). Additive only; every table, index and trigger starts with "intake_".
-- Nothing is ever deleted. Only an inquiry's status moves; every other row is insert-only.
-- Inquiries: who asked, what for, where from. flagged = the bot check said "suspect".
CREATE TABLE IF NOT EXISTS intake_inquiries (
    id TEXT PRIMARY KEY,
    contact TEXT NOT NULL,
    need TEXT NOT NULL,
    source TEXT NOT NULL,
    flagged INTEGER NOT NULL CHECK (flagged IN (0, 1)),
    status TEXT NOT NULL CHECK (status IN ('new', 'quoted', 'booked', 'closed', 'spam')),
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS intake_inquiries_status ON intake_inquiries (status, created_ms);
-- One row per status change, written in the same transaction as the change.
CREATE TABLE IF NOT EXISTS intake_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    inquiry_id TEXT NOT NULL REFERENCES intake_inquiries (id),
    action TEXT NOT NULL,
    from_s TEXT,
    to_s TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS intake_events_inquiry ON intake_events (inquiry_id, seq);
-- Quotes: a frozen lilith-pricing quote (JSON) per revision; the newest revision counts.
CREATE TABLE IF NOT EXISTS intake_quotes (
    id TEXT PRIMARY KEY,
    inquiry_id TEXT NOT NULL REFERENCES intake_inquiries (id),
    rev INTEGER NOT NULL CHECK (rev >= 1),
    snapshot TEXT NOT NULL,
    total_cents INTEGER NOT NULL CHECK (total_cents >= 0),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    UNIQUE (inquiry_id, rev)
);
-- Bookings: one slot [start_ms, end_ms) in UTC; day = the owner's local date.
CREATE TABLE IF NOT EXISTS intake_bookings (
    id TEXT PRIMARY KEY,
    inquiry_id TEXT NOT NULL UNIQUE REFERENCES intake_inquiries (id),
    quote_id TEXT NOT NULL REFERENCES intake_quotes (id),
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    day TEXT NOT NULL,
    tz TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    CHECK (end_ms > start_ms)
);
CREATE UNIQUE INDEX IF NOT EXISTS intake_bookings_start ON intake_bookings (start_ms);
CREATE INDEX IF NOT EXISTS intake_bookings_day ON intake_bookings (day);
CREATE INDEX IF NOT EXISTS intake_bookings_span ON intake_bookings (end_ms, start_ms);
-- Projects: the link from a booked inquiry to the work.
CREATE TABLE IF NOT EXISTS intake_projects (
    id TEXT PRIMARY KEY,
    inquiry_id TEXT NOT NULL UNIQUE REFERENCES intake_inquiries (id),
    booking_id TEXT NOT NULL UNIQUE REFERENCES intake_bookings (id),
    created_ms INTEGER NOT NULL
);
-- Double booking is impossible at the database level, whatever the caller does.
CREATE TRIGGER IF NOT EXISTS intake_bookings_no_overlap BEFORE INSERT ON intake_bookings
WHEN EXISTS (SELECT 1 FROM intake_bookings
             WHERE start_ms < NEW.end_ms AND NEW.start_ms < end_ms)
BEGIN SELECT RAISE(ABORT, 'intake slot overlaps a booking'); END;
CREATE TRIGGER IF NOT EXISTS intake_bookings_no_update BEFORE UPDATE ON intake_bookings
BEGIN SELECT RAISE(ABORT, 'intake_bookings is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_bookings_no_delete BEFORE DELETE ON intake_bookings
BEGIN SELECT RAISE(ABORT, 'intake_bookings is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_quotes_no_update BEFORE UPDATE ON intake_quotes
BEGIN SELECT RAISE(ABORT, 'intake quote snapshot is frozen'); END;
CREATE TRIGGER IF NOT EXISTS intake_quotes_no_delete BEFORE DELETE ON intake_quotes
BEGIN SELECT RAISE(ABORT, 'intake quote snapshot is frozen'); END;
CREATE TRIGGER IF NOT EXISTS intake_projects_no_update BEFORE UPDATE ON intake_projects
BEGIN SELECT RAISE(ABORT, 'intake_projects is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_projects_no_delete BEFORE DELETE ON intake_projects
BEGIN SELECT RAISE(ABORT, 'intake_projects is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_events_no_update BEFORE UPDATE ON intake_events
BEGIN SELECT RAISE(ABORT, 'intake_events is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_events_no_delete BEFORE DELETE ON intake_events
BEGIN SELECT RAISE(ABORT, 'intake_events is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_inquiries_no_delete BEFORE DELETE ON intake_inquiries
BEGIN SELECT RAISE(ABORT, 'intake inquiries are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS intake_inquiries_status_only BEFORE UPDATE ON intake_inquiries
WHEN NEW.id IS NOT OLD.id OR NEW.contact IS NOT OLD.contact OR NEW.need IS NOT OLD.need
  OR NEW.source IS NOT OLD.source OR NEW.flagged IS NOT OLD.flagged
  OR NEW.created_ms IS NOT OLD.created_ms
BEGIN SELECT RAISE(ABORT, 'only an intake inquiry status may change'); END;
