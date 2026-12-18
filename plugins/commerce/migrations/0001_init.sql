-- Commerce v1 (W5-03a). Additive only; every table, index and trigger starts with "commerce_".
-- Integer cents. Nothing is deleted; only a reservation status (once) and an order state/pay_status move.
-- Products: identity (slug never changes); edits are new revision rows, newest wins.
CREATE TABLE IF NOT EXISTS commerce_products (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    created_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS commerce_product_revs (
    product_id TEXT NOT NULL REFERENCES commerce_products (id),
    rev INTEGER NOT NULL CHECK (rev >= 1),
    title TEXT NOT NULL,
    category TEXT NOT NULL,
    tax_group TEXT NOT NULL,
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    set_ms INTEGER NOT NULL,
    PRIMARY KEY (product_id, rev)
);
-- Variants: identity (sku unique, never changes); options, price and active are revisions.
CREATE TABLE IF NOT EXISTS commerce_variants (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES commerce_products (id),
    sku TEXT NOT NULL UNIQUE,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_variants_product ON commerce_variants (product_id);
CREATE TABLE IF NOT EXISTS commerce_variant_revs (
    variant_id TEXT NOT NULL REFERENCES commerce_variants (id),
    rev INTEGER NOT NULL CHECK (rev >= 1),
    options TEXT NOT NULL,
    price_cents INTEGER NOT NULL CHECK (price_cents >= 0),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    set_ms INTEGER NOT NULL,
    PRIMARY KEY (variant_id, rev)
);
-- Reservations: reserved -> committed | released | expired, once.
CREATE TABLE IF NOT EXISTS commerce_reservations (
    id TEXT PRIMARY KEY,
    variant_id TEXT NOT NULL REFERENCES commerce_variants (id),
    qty INTEGER NOT NULL CHECK (qty > 0),
    order_id TEXT,
    status TEXT NOT NULL CHECK (status IN ('reserved', 'committed', 'released', 'expired')),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    closed_ms INTEGER
);
CREATE INDEX IF NOT EXISTS commerce_reservations_live ON commerce_reservations (status, expires_ms);
CREATE INDEX IF NOT EXISTS commerce_reservations_order ON commerce_reservations (order_id);
-- Stock moves: the ledger. on_hand and available are derived sums, never stored.
CREATE TABLE IF NOT EXISTS commerce_stock_moves (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    variant_id TEXT NOT NULL REFERENCES commerce_variants (id),
    kind TEXT NOT NULL CHECK (kind IN ('receive', 'reserve', 'commit', 'release', 'adjust')),
    qty INTEGER NOT NULL CHECK (qty <> 0 AND (kind = 'adjust' OR qty > 0)),
    reservation_id TEXT,
    reason TEXT NOT NULL,
    at_ms INTEGER NOT NULL,
    CHECK (kind <> 'adjust' OR length(reason) > 0)
);
CREATE INDEX IF NOT EXISTS commerce_stock_moves_variant ON commerce_stock_moves (variant_id, kind);
-- Orders: state and pay_status move (each change is an event row in the same tx).
CREATE TABLE IF NOT EXISTS commerce_orders (
    id TEXT PRIMARY KEY,
    buyer TEXT NOT NULL,
    currency TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('draft', 'placed', 'paid', 'fulfilling',
        'fulfilled', 'cancelled', 'refund_pending', 'refunded')),
    pay_status TEXT CHECK (pay_status IN ('pending', 'authorized', 'captured',
        'partially_refunded', 'refunded', 'voided')),
    created_ms INTEGER NOT NULL
);
-- Draft lines: (order, variant) qty history; newest row wins, qty 0 removes.
CREATE TABLE IF NOT EXISTS commerce_draft_lines (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id TEXT NOT NULL REFERENCES commerce_orders (id),
    variant_id TEXT NOT NULL REFERENCES commerce_variants (id),
    qty INTEGER NOT NULL CHECK (qty >= 0),
    set_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_draft_lines_order ON commerce_draft_lines (order_id, variant_id, seq);
-- Sale snapshot: copied on place; catalog edits never reach it.
CREATE TABLE IF NOT EXISTS commerce_order_lines (
    order_id TEXT NOT NULL REFERENCES commerce_orders (id),
    line_no INTEGER NOT NULL,
    variant_id TEXT NOT NULL,
    sku TEXT NOT NULL,
    title TEXT NOT NULL,
    options TEXT NOT NULL,
    category TEXT NOT NULL,
    tax_group TEXT NOT NULL,
    unit_cents INTEGER NOT NULL CHECK (unit_cents >= 0),
    qty INTEGER NOT NULL CHECK (qty > 0),
    reservation_id TEXT NOT NULL,
    PRIMARY KEY (order_id, line_no)
);
CREATE TABLE IF NOT EXISTS commerce_order_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id TEXT NOT NULL REFERENCES commerce_orders (id),
    field TEXT NOT NULL CHECK (field IN ('state', 'payment')),
    from_v TEXT,
    to_v TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS commerce_order_events_order ON commerce_order_events (order_id, seq);
CREATE TRIGGER IF NOT EXISTS commerce_products_no_update BEFORE UPDATE ON commerce_products
BEGIN SELECT RAISE(ABORT, 'commerce_products is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_products_no_delete BEFORE DELETE ON commerce_products
BEGIN SELECT RAISE(ABORT, 'commerce_products is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_product_revs_no_update BEFORE UPDATE ON commerce_product_revs
BEGIN SELECT RAISE(ABORT, 'commerce_product_revs is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_product_revs_no_delete BEFORE DELETE ON commerce_product_revs
BEGIN SELECT RAISE(ABORT, 'commerce_product_revs is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_variants_no_update BEFORE UPDATE ON commerce_variants
BEGIN SELECT RAISE(ABORT, 'commerce_variants is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_variants_no_delete BEFORE DELETE ON commerce_variants
BEGIN SELECT RAISE(ABORT, 'commerce_variants is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_variant_revs_no_update BEFORE UPDATE ON commerce_variant_revs
BEGIN SELECT RAISE(ABORT, 'commerce_variant_revs is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_variant_revs_no_delete BEFORE DELETE ON commerce_variant_revs
BEGIN SELECT RAISE(ABORT, 'commerce_variant_revs is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_stock_moves_no_update BEFORE UPDATE ON commerce_stock_moves
BEGIN SELECT RAISE(ABORT, 'commerce_stock_moves is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_stock_moves_no_delete BEFORE DELETE ON commerce_stock_moves
BEGIN SELECT RAISE(ABORT, 'commerce_stock_moves is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_draft_lines_no_update BEFORE UPDATE ON commerce_draft_lines
BEGIN SELECT RAISE(ABORT, 'commerce_draft_lines is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_draft_lines_no_delete BEFORE DELETE ON commerce_draft_lines
BEGIN SELECT RAISE(ABORT, 'commerce_draft_lines is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_lines_no_update BEFORE UPDATE ON commerce_order_lines
BEGIN SELECT RAISE(ABORT, 'commerce_order_lines is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_lines_no_delete BEFORE DELETE ON commerce_order_lines
BEGIN SELECT RAISE(ABORT, 'commerce_order_lines is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_events_no_update BEFORE UPDATE ON commerce_order_events
BEGIN SELECT RAISE(ABORT, 'commerce_order_events is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_events_no_delete BEFORE DELETE ON commerce_order_events
BEGIN SELECT RAISE(ABORT, 'commerce_order_events is append-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_reservations_no_delete BEFORE DELETE ON commerce_reservations
BEGIN SELECT RAISE(ABORT, 'commerce_reservations are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS commerce_reservations_close_once BEFORE UPDATE ON commerce_reservations
WHEN OLD.status <> 'reserved' OR NEW.status = 'reserved'
  OR NEW.id IS NOT OLD.id OR NEW.variant_id IS NOT OLD.variant_id OR NEW.qty IS NOT OLD.qty
  OR NEW.order_id IS NOT OLD.order_id OR NEW.created_ms IS NOT OLD.created_ms
  OR NEW.expires_ms IS NOT OLD.expires_ms
BEGIN SELECT RAISE(ABORT, 'commerce reservation is closed or immutable'); END;
CREATE TRIGGER IF NOT EXISTS commerce_orders_no_delete BEFORE DELETE ON commerce_orders
BEGIN SELECT RAISE(ABORT, 'commerce_orders are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS commerce_orders_fixed BEFORE UPDATE ON commerce_orders
WHEN NEW.id IS NOT OLD.id OR NEW.buyer IS NOT OLD.buyer OR NEW.currency IS NOT OLD.currency
  OR NEW.created_ms IS NOT OLD.created_ms
BEGIN SELECT RAISE(ABORT, 'only an order state or pay_status may change'); END;
