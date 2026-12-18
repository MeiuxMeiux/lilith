-- SMS sealed numbers (W5-11c). Additive only; every table, index and trigger starts "sms_".
-- Numbers at rest: number_idx = hex HMAC-SHA256 (vault MAC key, domain "sms.number") for
-- equality lookups, number_sealed = vault-sealed E.164 for display (last four) and send.
-- Legacy plaintext rows (0001) cannot be blanked: their tables refuse UPDATE and nothing is
-- ever removed. The plugin copies them forward (copied_from) before any sealed read/write.
--
-- Key check: the first MAC of a fixed canary under the sealer in use. A sealer with another
-- key (whose lookups would silently miss every opt-out) is refused instead.
CREATE TABLE IF NOT EXISTS sms_seal_check (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    mac TEXT NOT NULL CHECK (length(mac) = 64),
    set_ms INTEGER NOT NULL
);
-- Opt-outs, sealed: insert-only revisions, the newest row (seq) per number_idx decides.
CREATE TABLE IF NOT EXISTS sms_optouts_sealed (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    number_idx TEXT NOT NULL CHECK (length(number_idx) = 64),
    number_sealed BLOB NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('out', 'in')),
    source TEXT NOT NULL CHECK (source IN ('keyword', 'admin')),
    word TEXT NOT NULL DEFAULT '',
    set_ms INTEGER NOT NULL,
    copied_from INTEGER UNIQUE
);
CREATE INDEX IF NOT EXISTS sms_optouts_sealed_idx ON sms_optouts_sealed (number_idx, seq);
-- Outbox recipient, sealed: one side row per outbox row (new rows store to_number '').
CREATE TABLE IF NOT EXISTS sms_outbox_to (
    outbox_id INTEGER PRIMARY KEY REFERENCES sms_outbox (id),
    to_idx TEXT NOT NULL CHECK (length(to_idx) = 64),
    to_sealed BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS sms_outbox_to_idx ON sms_outbox_to (to_idx);
-- Legacy outbox rows still holding a plaintext number (bounded: no new ones are written).
CREATE INDEX IF NOT EXISTS sms_outbox_legacy ON sms_outbox (id) WHERE to_number <> '';
-- New plaintext is refused at the database: opt-outs go to the sealed table, outbox rows
-- carry an empty to_number.
CREATE TRIGGER IF NOT EXISTS sms_optouts_legacy_closed BEFORE INSERT ON sms_optouts
BEGIN SELECT RAISE(ABORT, 'sms_optouts is legacy: write sms_optouts_sealed'); END;
CREATE TRIGGER IF NOT EXISTS sms_outbox_no_plain BEFORE INSERT ON sms_outbox
WHEN NEW.to_number <> ''
BEGIN SELECT RAISE(ABORT, 'sms_outbox.to_number must be empty: seal into sms_outbox_to'); END;
CREATE TRIGGER IF NOT EXISTS sms_seal_check_no_update BEFORE UPDATE ON sms_seal_check
BEGIN SELECT RAISE(ABORT, 'sms_seal_check is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_seal_check_no_delete BEFORE DELETE ON sms_seal_check
BEGIN SELECT RAISE(ABORT, 'sms_seal_check is insert-only') WHERE OLD.seq IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS sms_optouts_sealed_no_update BEFORE UPDATE ON sms_optouts_sealed
BEGIN SELECT RAISE(ABORT, 'sms_optouts_sealed is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_optouts_sealed_no_delete BEFORE DELETE ON sms_optouts_sealed
BEGIN SELECT RAISE(ABORT, 'sms_optouts_sealed is insert-only') WHERE OLD.seq IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS sms_outbox_to_no_update BEFORE UPDATE ON sms_outbox_to
BEGIN SELECT RAISE(ABORT, 'sms_outbox_to is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_outbox_to_no_delete BEFORE DELETE ON sms_outbox_to
BEGIN SELECT RAISE(ABORT, 'sms_outbox_to is insert-only') WHERE OLD.outbox_id IS NOT NULL; END;
