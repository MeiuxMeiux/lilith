-- Day-of (DD-08). Own tables (runs_), additive. Times are UTC ms.
-- Day-of plan shapes scale with the run's block: `pct` = percent of the block from start.
INSERT INTO runs_config (key, value) VALUES
  ('dayof_legs', '[{"id":"depart","label":"Depart","pct":0},{"id":"arrive","label":"Arrive","pct":8},{"id":"leave","label":"Leave venue","pct":92},{"id":"return","label":"Return","pct":100}]'),
  ('dayof_menu', '[{"label":"Snack","pct":40}]'),
  ('dayof_reminder_pct', '85');

-- Stops, append-only: the latest row wins. run_id NULL = the global default; a row with
-- cleared = 1 drops a run's override back to the default. Every row stays (history).
CREATE TABLE runs_stops (
  id INTEGER PRIMARY KEY, run_id TEXT, name TEXT NOT NULL, address TEXT NOT NULL DEFAULT '',
  at_min INTEGER NOT NULL DEFAULT 0, cleared INTEGER NOT NULL DEFAULT 0,
  by_user TEXT NOT NULL, at_ms INTEGER NOT NULL);
CREATE INDEX runs_stops_run ON runs_stops (run_id, id);

-- Per-run leg overrides of the dayof_legs shape (NULL = keep the shape's value, so a moved
-- run's legs move with it); counted = the last headcount.
CREATE TABLE runs_legs (
  run_id TEXT NOT NULL, leg TEXT NOT NULL, label TEXT, at_ms INTEGER,
  expected INTEGER, counted INTEGER, by_user TEXT NOT NULL DEFAULT '', at_upd INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (run_id, leg));

-- Every headcount as taken (append-only).
CREATE TABLE runs_leg_counts (
  id INTEGER PRIMARY KEY, run_id TEXT NOT NULL, leg TEXT NOT NULL, counted INTEGER NOT NULL,
  by_user TEXT NOT NULL, at_ms INTEGER NOT NULL);

-- Check-in / check-out per dependent per leg (append-only; the latest row is the state).
CREATE TABLE runs_checkins (
  id INTEGER PRIMARY KEY, run_id TEXT NOT NULL, dependent TEXT NOT NULL, leg TEXT NOT NULL,
  dir TEXT NOT NULL CHECK (dir IN ('in','out')), pickup_id TEXT, by_user TEXT NOT NULL,
  at_ms INTEGER NOT NULL);
CREATE INDEX runs_checkins_run ON runs_checkins (run_id, dependent, leg, id);

CREATE TABLE runs_incidents (
  id TEXT PRIMARY KEY, run_id TEXT NOT NULL, dependent TEXT, leg TEXT, kind TEXT NOT NULL,
  note TEXT NOT NULL, at_ms INTEGER NOT NULL, by_user TEXT NOT NULL, logged_ms INTEGER NOT NULL);

-- Per-run menu override (append-only; latest wins), items JSON as dayof_menu.
CREATE TABLE runs_menu (
  id INTEGER PRIMARY KEY, run_id TEXT NOT NULL, items TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '',
  by_user TEXT NOT NULL, at_ms INTEGER NOT NULL);

-- Offline-tolerant writes: (client, key) applied once; a replay is answered, not re-applied.
CREATE TABLE runs_day_ops (
  client TEXT NOT NULL, key TEXT NOT NULL, run_id TEXT NOT NULL, op TEXT NOT NULL,
  at_ms INTEGER NOT NULL, PRIMARY KEY (client, key));
