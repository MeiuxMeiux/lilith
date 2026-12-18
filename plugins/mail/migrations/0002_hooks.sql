-- Mail v2 (M8-02): webhooks, suppression, inbound. Additive only; names start "mail_".
-- Delivery webhooks stamp the outbox row (status stays in the v1 set).
ALTER TABLE mail_outbox ADD COLUMN delivered_ms INTEGER;
CREATE INDEX IF NOT EXISTS mail_outbox_provider ON mail_outbox (provider_id);
-- Suppressions are append-only: the newest row per address wins; un-suppress = new row
-- with active = 0. Rows are never updated or deleted.
CREATE TABLE IF NOT EXISTS mail_suppressions (
    id INTEGER PRIMARY KEY,
    addr TEXT NOT NULL,
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    reason TEXT NOT NULL
        CHECK (reason IN ('hard_bounce', 'complaint', 'manual', 'unsuppress')),
    provider_id TEXT,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_suppressions_addr ON mail_suppressions (addr, id);
CREATE TRIGGER IF NOT EXISTS mail_suppressions_keep BEFORE DELETE ON mail_suppressions
BEGIN SELECT RAISE(ABORT, 'mail suppressions are never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS mail_suppressions_frozen BEFORE UPDATE ON mail_suppressions
BEGIN SELECT RAISE(ABORT, 'mail suppressions are append-only') WHERE OLD.id IS NOT NULL; END;
-- A new suppression holds every still-queued row to that address.
CREATE TRIGGER IF NOT EXISTS mail_suppressions_hold AFTER INSERT ON mail_suppressions
WHEN NEW.active = 1
BEGIN UPDATE mail_outbox SET status = 'held', last_error = 'suppressed',
    updated_ms = NEW.created_ms
    WHERE status = 'queued' AND lower(trim(to_addr)) = NEW.addr; END;
-- A row queued (new, or back from a retry) to a suppressed address is held at once,
-- so the drain never claims it.
CREATE TRIGGER IF NOT EXISTS mail_outbox_suppressed_new AFTER INSERT ON mail_outbox
WHEN NEW.status = 'queued' AND (SELECT active FROM mail_suppressions
    WHERE addr = lower(trim(NEW.to_addr)) ORDER BY id DESC LIMIT 1) = 1
BEGIN UPDATE mail_outbox SET status = 'held', last_error = 'suppressed'
    WHERE id = NEW.id; END;
CREATE TRIGGER IF NOT EXISTS mail_outbox_suppressed_retry AFTER UPDATE OF status ON mail_outbox
WHEN NEW.status = 'queued' AND (SELECT active FROM mail_suppressions
    WHERE addr = lower(trim(NEW.to_addr)) ORDER BY id DESC LIMIT 1) = 1
BEGIN UPDATE mail_outbox SET status = 'held', last_error = 'suppressed'
    WHERE id = NEW.id; END;
-- Inbound mail for the admin inbox: plain text only. The HTML part is reduced to text
-- server-side before insert; raw HTML is never stored.
CREATE TABLE IF NOT EXISTS mail_inbox (
    id INTEGER PRIMARY KEY,
    provider_id TEXT NOT NULL UNIQUE,
    from_addr TEXT NOT NULL,
    to_addr TEXT NOT NULL,
    subject TEXT NOT NULL,
    text_body TEXT NOT NULL,
    html_text TEXT NOT NULL,
    received_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_inbox_received ON mail_inbox (received_ms);
CREATE TRIGGER IF NOT EXISTS mail_inbox_keep BEFORE DELETE ON mail_inbox
BEGIN SELECT RAISE(ABORT, 'mail inbox rows are never deleted') WHERE OLD.id IS NOT NULL; END;
