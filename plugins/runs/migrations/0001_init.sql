-- Runs (DD-06). Own tables (runs_), additive. Money is integer cents; times are UTC ms.
CREATE TABLE runs_config (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO runs_config (key, value) VALUES
  ('booking_enabled', 'false'), ('seats', '10'), ('list_cents', '12000'),
  ('hold_minutes', '15'), ('offer_hours', '12'), ('block_minutes', '240'),
  ('sibling_on', 'false'), ('sibling_pct', '10'), ('policy_version', '1'),
  ('operator_refund_pct', '100');

CREATE TABLE runs_templates (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, weekdays TEXT NOT NULL, start_min INTEGER NOT NULL,
  block_min INTEGER NOT NULL DEFAULT 240, from_day TEXT NOT NULL, to_day TEXT NOT NULL,
  skip TEXT NOT NULL DEFAULT '', tz TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 0,
  created_ms INTEGER NOT NULL);

CREATE TABLE runs_items (
  id TEXT PRIMARY KEY, template_id TEXT, day TEXT NOT NULL, starts_ms INTEGER NOT NULL,
  ends_ms INTEGER NOT NULL, tz TEXT NOT NULL, seats INTEGER, list_cents INTEGER,
  open INTEGER NOT NULL DEFAULT 0, cancelled INTEGER NOT NULL DEFAULT 0,
  created_ms INTEGER NOT NULL);
CREATE UNIQUE INDEX runs_items_tpl_start ON runs_items (template_id, starts_ms)
  WHERE template_id IS NOT NULL;

-- A named promo: fixed sale price | amount off | percent off; run_id NULL = global.
CREATE TABLE runs_promos (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL CHECK (kind IN ('fixed','off','pct')),
  value INTEGER NOT NULL, run_id TEXT, starts_ms INTEGER NOT NULL DEFAULT 0, ends_ms INTEGER,
  active INTEGER NOT NULL DEFAULT 1);
INSERT INTO runs_promos (id, name, kind, value) VALUES ('seed-launch', 'Launch special', 'fixed', 10000);

-- Coupons by code hash; `stacks` = may combine with the sibling discount (admin rule).
CREATE TABLE runs_coupons (
  id TEXT PRIMARY KEY, code_hash TEXT NOT NULL UNIQUE, kind TEXT NOT NULL CHECK (kind IN ('off','pct')),
  value INTEGER NOT NULL, max_uses INTEGER, stacks INTEGER NOT NULL DEFAULT 0,
  active INTEGER NOT NULL DEFAULT 1);

-- Add-ons: flat cents, or per-zone cents (runs_addon_zones); cap = per run.
CREATE TABLE runs_addons (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, mode TEXT NOT NULL CHECK (mode IN ('flat','zone')),
  cents INTEGER NOT NULL DEFAULT 0, cap INTEGER, active INTEGER NOT NULL DEFAULT 1);
CREATE TABLE runs_addon_zones (addon_id TEXT NOT NULL, zone TEXT NOT NULL, cents INTEGER NOT NULL,
  PRIMARY KEY (addon_id, zone));

-- Seats: one per dependent per run while live. Prices frozen at hold.
CREATE TABLE runs_seats (
  id TEXT PRIMARY KEY, run_id TEXT NOT NULL, dependent TEXT NOT NULL, guardian TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN
    ('held','pending_checks','confirmed','waitlisted','cancelled','rain_checked')),
  hold_until INTEGER, list_cents INTEGER NOT NULL, promo TEXT, price_cents INTEGER NOT NULL,
  discount_cents INTEGER NOT NULL DEFAULT 0, coupon_id TEXT, addons_cents INTEGER NOT NULL DEFAULT 0,
  total_cents INTEGER NOT NULL, paid_cents INTEGER NOT NULL DEFAULT 0,
  refund_cents INTEGER NOT NULL DEFAULT 0, policy_version INTEGER NOT NULL,
  created_ms INTEGER NOT NULL, updated_ms INTEGER NOT NULL);
CREATE UNIQUE INDEX runs_seats_live ON runs_seats (run_id, dependent)
  WHERE state IN ('held','pending_checks','confirmed');
CREATE TABLE runs_seat_addons (seat_id TEXT NOT NULL, addon_id TEXT NOT NULL, zone TEXT,
  cents INTEGER NOT NULL, PRIMARY KEY (seat_id, addon_id));

CREATE TABLE runs_events (
  id INTEGER PRIMARY KEY, seat_id TEXT NOT NULL, action TEXT NOT NULL, from_s TEXT, to_s TEXT NOT NULL,
  by_user TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', at_ms INTEGER NOT NULL);

CREATE TABLE runs_payments (
  id TEXT PRIMARY KEY, seat_id TEXT NOT NULL, method TEXT NOT NULL, cents INTEGER NOT NULL,
  note TEXT NOT NULL DEFAULT '', by_user TEXT NOT NULL, at_ms INTEGER NOT NULL);

CREATE TABLE runs_waitlist (
  id TEXT PRIMARY KEY, run_id TEXT NOT NULL, dependent TEXT NOT NULL, guardian TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('waiting','offered','taken','expired','left')),
  offer_until INTEGER, created_ms INTEGER NOT NULL);

-- Refund tiers: hours before start -> percent of paid. Operator cancel uses config.
CREATE TABLE runs_refund_tiers (min_hours INTEGER PRIMARY KEY, pct INTEGER NOT NULL);
INSERT INTO runs_refund_tiers (min_hours, pct) VALUES (72, 100), (24, 50), (0, 0);

-- One notice event per affected guardian when a run moves (notify delivers, DD-15).
CREATE TABLE runs_notices (
  id INTEGER PRIMARY KEY, run_id TEXT NOT NULL, guardian TEXT NOT NULL, kind TEXT NOT NULL,
  detail TEXT NOT NULL, at_ms INTEGER NOT NULL);
