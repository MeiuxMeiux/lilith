-- SMS A2P 10DLC wizard (W5-09). Additive only; every name starts "sms_".
-- One insert-only row per event on a dry-run plan: created (the exact body that would be
-- sent and its cost line), approved (by the owner, after step-up), executed (submitted,
-- with the provider resource id). The kernel audit chain gets a row in the same tx.
CREATE TABLE IF NOT EXISTS sms_a2p_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    step TEXT NOT NULL CHECK (step IN ('brand', 'campaign')),
    event TEXT NOT NULL CHECK (event IN ('created', 'approved', 'executed')),
    plan_hash TEXT NOT NULL CHECK (length(plan_hash) = 64),
    body TEXT NOT NULL,
    once_micros INTEGER NOT NULL CHECK (once_micros >= 0),
    month_micros INTEGER NOT NULL CHECK (month_micros >= 0),
    resource_id TEXT NOT NULL DEFAULT '',
    at_ms INTEGER NOT NULL,
    by_who TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS sms_a2p_events_hash ON sms_a2p_events (plan_hash, seq);
CREATE TRIGGER IF NOT EXISTS sms_a2p_events_no_update BEFORE UPDATE ON sms_a2p_events
BEGIN SELECT RAISE(ABORT, 'sms_a2p_events is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_a2p_events_no_delete BEFORE DELETE ON sms_a2p_events
BEGIN SELECT RAISE(ABORT, 'sms_a2p_events is insert-only') WHERE OLD.seq IS NOT NULL; END;
