-- Commerce v3 (W5-04c): the contact email frozen onto an order at checkout. Additive only:
-- a side table keyed by order id, so orders placed before it simply have no row (NULL).
-- source: 'given' (posted at checkout) or 'profile' (the member's profile email at place time).
CREATE TABLE IF NOT EXISTS commerce_order_emails (
    order_id TEXT PRIMARY KEY REFERENCES commerce_orders (id),
    email TEXT NOT NULL CHECK (length(email) BETWEEN 3 AND 254),
    source TEXT NOT NULL CHECK (source IN ('given', 'profile')),
    at_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS commerce_order_emails_no_update BEFORE UPDATE ON commerce_order_emails
BEGIN SELECT RAISE(ABORT, 'commerce_order_emails is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS commerce_order_emails_no_delete BEFORE DELETE ON commerce_order_emails
BEGIN SELECT RAISE(ABORT, 'commerce_order_emails is insert-only'); END;
