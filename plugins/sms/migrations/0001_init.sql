-- SMS v1 (W5-11a). Additive only; every table, index and trigger starts with "sms_".
-- State: insert-only revisions; the newest row decides. No row = 'off'.
CREATE TABLE IF NOT EXISTS sms_state (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    state TEXT NOT NULL CHECK (state IN
        ('not_set_up', 'untested', 'ok', 'degraded', 'down', 'off', 'capped')),
    reason TEXT NOT NULL DEFAULT '',
    set_ms INTEGER NOT NULL,
    set_by TEXT NOT NULL
);
-- Opt-outs keyed by E.164 number: insert-only revisions, the newest row per number decides.
CREATE TABLE IF NOT EXISTS sms_optouts (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    number TEXT NOT NULL CHECK (number GLOB '+[1-9]*' AND length(number) BETWEEN 9 AND 16),
    action TEXT NOT NULL CHECK (action IN ('out', 'in')),
    source TEXT NOT NULL CHECK (source IN ('keyword', 'admin')),
    word TEXT NOT NULL DEFAULT '',
    set_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sms_optouts_number ON sms_optouts (number, seq);
-- Outbox: one row per message, unique idempotency key, never deleted; sent is final.
-- day = local day number (settings tz) used by the day cap.
CREATE TABLE IF NOT EXISTS sms_outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idem_key TEXT NOT NULL UNIQUE,
    to_number TEXT NOT NULL,
    purpose TEXT NOT NULL,
    body TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued', 'sending', 'sent', 'failed', 'refused')),
    reason TEXT,
    provider_id TEXT,
    day INTEGER,
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sms_outbox_day ON sms_outbox (day, status);
CREATE TRIGGER IF NOT EXISTS sms_state_no_update BEFORE UPDATE ON sms_state
BEGIN SELECT RAISE(ABORT, 'sms_state is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_state_no_delete BEFORE DELETE ON sms_state
BEGIN SELECT RAISE(ABORT, 'sms_state is insert-only') WHERE OLD.seq IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS sms_optouts_no_update BEFORE UPDATE ON sms_optouts
BEGIN SELECT RAISE(ABORT, 'sms_optouts is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_optouts_no_delete BEFORE DELETE ON sms_optouts
BEGIN SELECT RAISE(ABORT, 'sms_optouts is insert-only') WHERE OLD.seq IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS sms_outbox_no_delete BEFORE DELETE ON sms_outbox
BEGIN SELECT RAISE(ABORT, 'sms_outbox rows are never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS sms_outbox_sent_final BEFORE UPDATE ON sms_outbox
WHEN OLD.status = 'sent' OR NEW.idem_key IS NOT OLD.idem_key
  OR NEW.to_number IS NOT OLD.to_number OR NEW.body IS NOT OLD.body
BEGIN SELECT RAISE(ABORT, 'sms outbox row is sent or immutable'); END;
