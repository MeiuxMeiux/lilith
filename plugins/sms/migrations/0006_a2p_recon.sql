-- SMS A2P claim reconciliation (SMS-A2P-RECON). Additive only; every name starts "sms_".
-- A stuck claim (no executed event, older than the threshold) is resolved by the operator
-- with one insert-only resolution row per claim generation: 'released' (the provider did
-- not act: the step may be claimed again, as generation gen + 1 in sms_a2p_reclaims) or
-- 'confirmed' (the provider did act: an executed event with the stated resource id is
-- appended and the claim stays). Generation 0 is the sms_a2p_claims row (0005), never
-- updated or deleted. Composite primary keys make a double release or reclaim conflict.
CREATE TABLE IF NOT EXISTS sms_a2p_reclaims (
    step TEXT NOT NULL CHECK (step IN ('brand', 'campaign')),
    gen INTEGER NOT NULL CHECK (gen >= 1),
    plan_hash TEXT NOT NULL CHECK (length(plan_hash) = 64),
    at_ms INTEGER NOT NULL,
    by_who TEXT NOT NULL,
    PRIMARY KEY (step, gen)
);
CREATE TABLE IF NOT EXISTS sms_a2p_resolutions (
    step TEXT NOT NULL CHECK (step IN ('brand', 'campaign')),
    gen INTEGER NOT NULL CHECK (gen >= 0),
    outcome TEXT NOT NULL CHECK (outcome IN ('released', 'confirmed')),
    at_ms INTEGER NOT NULL,
    by_who TEXT NOT NULL,
    PRIMARY KEY (step, gen)
);
CREATE TRIGGER IF NOT EXISTS sms_a2p_reclaims_no_update BEFORE UPDATE ON sms_a2p_reclaims
BEGIN SELECT RAISE(ABORT, 'sms_a2p_reclaims is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_a2p_reclaims_no_delete BEFORE DELETE ON sms_a2p_reclaims
BEGIN SELECT RAISE(ABORT, 'sms_a2p_reclaims is insert-only') WHERE OLD.step IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS sms_a2p_resolutions_no_update BEFORE UPDATE ON sms_a2p_resolutions
BEGIN SELECT RAISE(ABORT, 'sms_a2p_resolutions is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS sms_a2p_resolutions_no_delete BEFORE DELETE ON sms_a2p_resolutions
BEGIN SELECT RAISE(ABORT, 'sms_a2p_resolutions is insert-only') WHERE OLD.step IS NOT NULL; END;
