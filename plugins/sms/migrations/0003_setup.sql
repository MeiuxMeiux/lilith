-- SMS setup wizard progress (W5-12a). Additive only; every name starts "sms_".
-- One insert-only row per applied step: the plan hash the owner approved, the labelled
-- resource that was created or adopted, and the cost line at apply time (micro-dollars).
-- A step with a row is done; resume continues at the first step without one.
CREATE TABLE IF NOT EXISTS sms_setup_steps (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    step TEXT NOT NULL CHECK (step IN
        ('subaccount', 'brand', 'campaign', 'service', 'number', 'webhooks')),
    plan_hash TEXT NOT NULL CHECK (length(plan_hash) = 64),
    resource_id TEXT NOT NULL,
    label TEXT NOT NULL CHECK (label LIKE 'lilith:%'),
    adopted INTEGER NOT NULL CHECK (adopted IN (0, 1)),
    once_micros INTEGER NOT NULL CHECK (once_micros >= 0),
    month_micros INTEGER NOT NULL CHECK (month_micros >= 0),
    set_ms INTEGER NOT NULL,
    set_by TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS sms_setup_steps_step ON sms_setup_steps (step, seq);
CREATE TRIGGER IF NOT EXISTS sms_setup_steps_no_update BEFORE UPDATE ON sms_setup_steps
BEGIN SELECT RAISE(ABORT, 'sms_setup_steps is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_setup_steps_no_delete BEFORE DELETE ON sms_setup_steps
BEGIN SELECT RAISE(ABORT, 'sms_setup_steps is insert-only') WHERE OLD.seq IS NOT NULL; END;
