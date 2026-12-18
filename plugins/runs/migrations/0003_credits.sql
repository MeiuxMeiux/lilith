-- Credits, rain checks and a versioned cancel policy (DD-34). Own tables (runs_), additive.
-- Policy versions: rules (JSON) + the text guardians see. Hidden from the public until a
-- version is published; the seat already records the version it was booked under.
CREATE TABLE runs_policies (
  version INTEGER PRIMARY KEY, rules TEXT NOT NULL, text TEXT NOT NULL, by_user TEXT NOT NULL,
  at_ms INTEGER NOT NULL, published_ms INTEGER);
INSERT INTO runs_policies (version, rules, text, by_user, at_ms) VALUES (1,
  '{"cutoff_hours":48,"early":"refund_or_credit","late":"credit","no_show":"none","credit_months":12}',
  'Cancel 48 hours or more before the start: full refund or credit, your choice. Under 48 hours: credit only. No-show: nothing back. If we cancel, you get a rain check: credit for any future run, or a full refund on request.',
  'seed', 0);

-- Credits per guardian. `key` (cause + seat) makes every grant idempotent.
CREATE TABLE runs_credits (
  id TEXT PRIMARY KEY, guardian TEXT NOT NULL, cents INTEGER NOT NULL CHECK (cents > 0),
  key TEXT NOT NULL UNIQUE, seat_id TEXT, reason TEXT NOT NULL, expires_ms INTEGER NOT NULL,
  void_ms INTEGER, by_user TEXT NOT NULL, at_ms INTEGER NOT NULL);
CREATE INDEX runs_credits_guardian ON runs_credits (guardian, expires_ms);

-- Spends: what a credit paid toward a seat (one row per credit per seat).
CREATE TABLE runs_credit_uses (
  credit_id TEXT NOT NULL, seat_id TEXT NOT NULL, cents INTEGER NOT NULL CHECK (cents > 0),
  by_user TEXT NOT NULL, at_ms INTEGER NOT NULL, PRIMARY KEY (credit_id, seat_id));
