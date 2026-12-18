-- SMS A2P submit claims (SMS-A2P-SEC-1). Additive only; every name starts "sms_".
-- One insert-only row per step, written in its own write transaction BEFORE the provider
-- is called: a second concurrent run conflicts and is refused (in flight), and a step whose
-- submit outcome was never recorded (provider ok, event write failed) is never resubmitted
-- automatically. The operator reconciles a stuck claim; nothing here deletes it.
CREATE TABLE IF NOT EXISTS sms_a2p_claims (
    step TEXT PRIMARY KEY CHECK (step IN ('brand', 'campaign')),
    plan_hash TEXT NOT NULL CHECK (length(plan_hash) = 64),
    at_ms INTEGER NOT NULL,
    by_who TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS sms_a2p_claims_no_update BEFORE UPDATE ON sms_a2p_claims
BEGIN SELECT RAISE(ABORT, 'sms_a2p_claims is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_a2p_claims_no_delete BEFORE DELETE ON sms_a2p_claims
BEGIN SELECT RAISE(ABORT, 'sms_a2p_claims is insert-only') WHERE OLD.step IS NOT NULL; END;
