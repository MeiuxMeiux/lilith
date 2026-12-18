-- Booking board (DD-33). Own tables (runs_), additive. Times are UTC ms.
-- Admin-defined checks: `required` gates `confirmed`; inactive checks are hidden and never gate.
CREATE TABLE runs_checks (
  id TEXT PRIMARY KEY, label TEXT NOT NULL, required INTEGER NOT NULL DEFAULT 1,
  active INTEGER NOT NULL DEFAULT 1, sort INTEGER NOT NULL DEFAULT 0, created_ms INTEGER NOT NULL DEFAULT 0);
INSERT INTO runs_checks (id, label, required, sort) VALUES
  ('waiver', 'Our waiver signed', 1, 10),
  ('venue_member', 'Venue membership confirmed with the venue', 1, 20),
  ('venue_waiver', 'Venue waiver on file at the venue', 1, 30),
  ('emergency', 'Emergency contact verified', 1, 40),
  ('pickup', 'Pickup persons verified', 1, 50);

-- One row per seat per check: current value with who/when (history lives in runs_events).
CREATE TABLE runs_seat_checks (
  seat_id TEXT NOT NULL, check_id TEXT NOT NULL, ok INTEGER NOT NULL, by_user TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '', at_ms INTEGER NOT NULL, PRIMARY KEY (seat_id, check_id));
