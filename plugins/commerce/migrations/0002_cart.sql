-- Commerce v2 (W5-03b): carts, coupons, tax groups, totals, fulfilment. Additive only.
-- Carts: one per member or hashed guest token; status moves once (open -> checked_out | expired).
CREATE TABLE IF NOT EXISTS commerce_carts (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL,
    currency TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('open', 'checked_out', 'expired')),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    order_id TEXT,
    closed_ms INTEGER
);
CREATE INDEX IF NOT EXISTS commerce_carts_owner ON commerce_carts (owner, status);
CREATE INDEX IF NOT EXISTS commerce_carts_live ON commerce_carts (status, expires_ms);
-- Cart lines: (cart, variant) qty history; newest row wins, qty 0 removes.
CREATE TABLE IF NOT EXISTS commerce_cart_lines (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    cart_id TEXT NOT NULL REFERENCES commerce_carts (id),
    variant_id TEXT NOT NULL REFERENCES commerce_variants (id),
    qty INTEGER NOT NULL CHECK (qty >= 0),
    set_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_cart_lines_cart ON commerce_cart_lines (cart_id, variant_id, seq);
-- Coupons: the code is stored only as a SHA-256 hash. Never updated or deleted.
CREATE TABLE IF NOT EXISTS commerce_coupons (
    id TEXT PRIMARY KEY,
    code_hash TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('pct_bps', 'fixed_cents')),
    amount INTEGER NOT NULL CHECK (amount >= 0 AND (kind <> 'pct_bps' OR amount <= 10000)),
    min_subtotal INTEGER NOT NULL CHECK (min_subtotal >= 0),
    starts_ms INTEGER NOT NULL,
    ends_ms INTEGER,
    max_uses INTEGER CHECK (max_uses > 0),
    per_member_uses INTEGER CHECK (per_member_uses > 0),
    created_ms INTEGER NOT NULL
);
-- Redemptions: one row per checkout that used a coupon, counted inside that checkout's tx.
CREATE TABLE IF NOT EXISTS commerce_coupon_redemptions (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    coupon_id TEXT NOT NULL REFERENCES commerce_coupons (id),
    order_id TEXT NOT NULL REFERENCES commerce_orders (id),
    owner TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_coupon_redemptions_coupon ON commerce_coupon_redemptions (coupon_id, owner);
-- Tax groups: (group, region) rate revisions; the newest row wins.
CREATE TABLE IF NOT EXISTS commerce_tax_rates (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    tax_group TEXT NOT NULL,
    region TEXT NOT NULL,
    rate_bps INTEGER NOT NULL CHECK (rate_bps BETWEEN 0 AND 10000),
    set_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_tax_rates_key ON commerce_tax_rates (tax_group, region, seq);
-- Totals: frozen at checkout; the identity is a CHECK, so a wrong row cannot exist.
CREATE TABLE IF NOT EXISTS commerce_order_totals (
    order_id TEXT PRIMARY KEY REFERENCES commerce_orders (id),
    coupon_id TEXT,
    region TEXT NOT NULL,
    subtotal INTEGER NOT NULL CHECK (subtotal >= 0),
    discount INTEGER NOT NULL CHECK (discount BETWEEN 0 AND subtotal),
    tax INTEGER NOT NULL CHECK (tax >= 0),
    shipping INTEGER NOT NULL CHECK (shipping >= 0),
    total INTEGER NOT NULL,
    CHECK (total = subtotal - discount + tax + shipping)
);
-- Fulfilment: the driver chosen at checkout, then started / tracking / completed rows.
CREATE TABLE IF NOT EXISTS commerce_fulfilment_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id TEXT NOT NULL REFERENCES commerce_orders (id),
    driver TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('chosen', 'started', 'tracking', 'completed')),
    detail TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_fulfilment_events_order ON commerce_fulfilment_events (order_id, seq);
CREATE TRIGGER IF NOT EXISTS commerce_carts_no_delete BEFORE DELETE ON commerce_carts
BEGIN SELECT RAISE(ABORT, 'commerce_carts are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS commerce_carts_close_once BEFORE UPDATE ON commerce_carts
WHEN OLD.status <> 'open' OR NEW.status = 'open'
  OR NEW.id IS NOT OLD.id OR NEW.owner IS NOT OLD.owner OR NEW.currency IS NOT OLD.currency
  OR NEW.created_ms IS NOT OLD.created_ms OR NEW.expires_ms IS NOT OLD.expires_ms
BEGIN SELECT RAISE(ABORT, 'commerce cart is closed or immutable'); END;
CREATE TRIGGER IF NOT EXISTS commerce_cart_lines_no_update BEFORE UPDATE ON commerce_cart_lines
BEGIN SELECT RAISE(ABORT, 'commerce_cart_lines is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_cart_lines_no_delete BEFORE DELETE ON commerce_cart_lines
BEGIN SELECT RAISE(ABORT, 'commerce_cart_lines is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_coupons_no_update BEFORE UPDATE ON commerce_coupons
BEGIN SELECT RAISE(ABORT, 'commerce_coupons is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_coupons_no_delete BEFORE DELETE ON commerce_coupons
BEGIN SELECT RAISE(ABORT, 'commerce_coupons is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_coupon_redemptions_no_update BEFORE UPDATE ON commerce_coupon_redemptions
BEGIN SELECT RAISE(ABORT, 'commerce_coupon_redemptions is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_coupon_redemptions_no_delete BEFORE DELETE ON commerce_coupon_redemptions
BEGIN SELECT RAISE(ABORT, 'commerce_coupon_redemptions is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_tax_rates_no_update BEFORE UPDATE ON commerce_tax_rates
BEGIN SELECT RAISE(ABORT, 'commerce_tax_rates is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_tax_rates_no_delete BEFORE DELETE ON commerce_tax_rates
BEGIN SELECT RAISE(ABORT, 'commerce_tax_rates is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_totals_no_update BEFORE UPDATE ON commerce_order_totals
BEGIN SELECT RAISE(ABORT, 'commerce_order_totals is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_totals_no_delete BEFORE DELETE ON commerce_order_totals
BEGIN SELECT RAISE(ABORT, 'commerce_order_totals is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_fulfilment_events_no_update BEFORE UPDATE ON commerce_fulfilment_events
BEGIN SELECT RAISE(ABORT, 'commerce_fulfilment_events is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_fulfilment_events_no_delete BEFORE DELETE ON commerce_fulfilment_events
BEGIN SELECT RAISE(ABORT, 'commerce_fulfilment_events is append-only'); END;
