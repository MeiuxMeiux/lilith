-- Mail v4 (M8-04c): sealed addresses + list headers. Additive only; names start "mail_".
-- New rows keep addresses only as Sealer ciphertext plus a keyed hash. The legacy text
-- columns stay (no DROP): outbox to_addr is written '', suppressions addr is written as
-- the keyed hash (never '', which the 0002 triggers would match against blank to_addr).
ALTER TABLE mail_outbox ADD COLUMN to_sealed BLOB;
ALTER TABLE mail_outbox ADD COLUMN to_hash TEXT;
-- Non-secret extra headers as JSON [[name, value]]; List-Unsubscribe is never stored:
-- only the (base, sub, list) reference, the signed URL is rebuilt at send time.
ALTER TABLE mail_outbox ADD COLUMN headers_json TEXT;
ALTER TABLE mail_outbox ADD COLUMN unsub_base TEXT;
ALTER TABLE mail_outbox ADD COLUMN unsub_sub INTEGER;
ALTER TABLE mail_outbox ADD COLUMN unsub_list INTEGER;
CREATE INDEX IF NOT EXISTS mail_outbox_to_hash ON mail_outbox (to_hash, status);
-- Suppressions stay append-only (0002 freezes every UPDATE), so legacy plaintext rows are
-- sealed by appending a copy (copied_from = legacy id). Effective order per address is
-- COALESCE(copied_from, id): a copy sorts where its original did.
ALTER TABLE mail_suppressions ADD COLUMN addr_sealed BLOB;
ALTER TABLE mail_suppressions ADD COLUMN addr_hash TEXT;
ALTER TABLE mail_suppressions ADD COLUMN copied_from INTEGER;
CREATE UNIQUE INDEX IF NOT EXISTS mail_suppressions_copied ON mail_suppressions (copied_from);
CREATE INDEX IF NOT EXISTS mail_suppressions_hash ON mail_suppressions (addr_hash, id);
-- Hash matching (replaces the 0002 plaintext matching for every sealed row).
CREATE TRIGGER IF NOT EXISTS mail_suppressions_hold_hash AFTER INSERT ON mail_suppressions
WHEN NEW.addr_hash IS NOT NULL AND (SELECT active FROM mail_suppressions
    WHERE addr_hash = NEW.addr_hash ORDER BY COALESCE(copied_from, id) DESC LIMIT 1) = 1
BEGIN UPDATE mail_outbox SET status = 'held', last_error = 'suppressed',
    updated_ms = NEW.created_ms
    WHERE status = 'queued' AND to_hash = NEW.addr_hash; END;
CREATE TRIGGER IF NOT EXISTS mail_outbox_suppressed_hash_new AFTER INSERT ON mail_outbox
WHEN NEW.status = 'queued' AND NEW.to_hash IS NOT NULL AND (SELECT active
    FROM mail_suppressions WHERE addr_hash = NEW.to_hash
    ORDER BY COALESCE(copied_from, id) DESC LIMIT 1) = 1
BEGIN UPDATE mail_outbox SET status = 'held', last_error = 'suppressed'
    WHERE id = NEW.id; END;
-- Back to queued (retry) or newly hashed (backfill) while suppressed: held at once.
CREATE TRIGGER IF NOT EXISTS mail_outbox_suppressed_hash_upd
AFTER UPDATE OF status, to_hash ON mail_outbox
WHEN NEW.status = 'queued' AND NEW.to_hash IS NOT NULL AND (SELECT active
    FROM mail_suppressions WHERE addr_hash = NEW.to_hash
    ORDER BY COALESCE(copied_from, id) DESC LIMIT 1) = 1
BEGIN UPDATE mail_outbox SET status = 'held', last_error = 'suppressed'
    WHERE id = NEW.id; END;
