-- Credits v1 (W5-05a). Additive only; every table, index and trigger starts with "credits_".
-- Every table is append-only: no row is ever deleted, and only a hold's status may move.
-- Grants: units that arrive (daily_free | purchase | admin | refund). day = UTC day
-- number (daily_free only); ref = order ref (purchase), admin id (admin), hold (refund).
CREATE TABLE IF NOT EXISTS credits_grants (
    id TEXT PRIMARY KEY,
    holder TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('daily_free', 'purchase', 'admin', 'refund')),
    units INTEGER NOT NULL CHECK (units > 0),
    day INTEGER,
    ref TEXT,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER
);
CREATE INDEX IF NOT EXISTS credits_grants_holder ON credits_grants (holder, expires_ms);
CREATE UNIQUE INDEX IF NOT EXISTS credits_grants_daily ON credits_grants (holder, day)
    WHERE kind = 'daily_free';
CREATE UNIQUE INDEX IF NOT EXISTS credits_grants_ref ON credits_grants (kind, ref)
    WHERE kind IN ('purchase', 'refund');
-- Holds: reserved -> settled | released | expired, once. Counted against the day caps.
CREATE TABLE IF NOT EXISTS credits_holds (
    id TEXT PRIMARY KEY,
    holder TEXT NOT NULL,
    guest INTEGER NOT NULL CHECK (guest IN (0, 1)),
    feature TEXT NOT NULL,
    units INTEGER NOT NULL CHECK (units > 0),
    day INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('reserved', 'settled', 'released', 'expired')),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    settled_ms INTEGER
);
CREATE INDEX IF NOT EXISTS credits_holds_day ON credits_holds (day, status, holder);
CREATE INDEX IF NOT EXISTS credits_holds_live ON credits_holds (status, expires_ms);
-- Draws: which grants a hold took its units from (oldest-expiring first).
CREATE TABLE IF NOT EXISTS credits_draws (
    hold_id TEXT NOT NULL REFERENCES credits_holds (id),
    grant_id TEXT NOT NULL REFERENCES credits_grants (id),
    units INTEGER NOT NULL CHECK (units > 0),
    PRIMARY KEY (hold_id, grant_id)
);
CREATE INDEX IF NOT EXISTS credits_draws_grant ON credits_draws (grant_id);
-- Entitlements: (holder, feature) history; the newest row wins, revoke is a new row.
CREATE TABLE IF NOT EXISTS credits_entitlements (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    holder TEXT NOT NULL,
    feature TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('grant', 'revoke')),
    source TEXT NOT NULL CHECK (source IN ('purchase', 'admin')),
    expires_ms INTEGER,
    set_ms INTEGER NOT NULL,
    set_by TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS credits_entitlements_key ON credits_entitlements (holder, feature, seq);
CREATE TRIGGER IF NOT EXISTS credits_grants_no_update BEFORE UPDATE ON credits_grants
BEGIN SELECT RAISE(ABORT, 'credits_grants is append-only'); END;
CREATE TRIGGER IF NOT EXISTS credits_grants_no_delete BEFORE DELETE ON credits_grants
BEGIN SELECT RAISE(ABORT, 'credits_grants is append-only'); END;
CREATE TRIGGER IF NOT EXISTS credits_draws_no_update BEFORE UPDATE ON credits_draws
BEGIN SELECT RAISE(ABORT, 'credits_draws is append-only'); END;
CREATE TRIGGER IF NOT EXISTS credits_draws_no_delete BEFORE DELETE ON credits_draws
BEGIN SELECT RAISE(ABORT, 'credits_draws is append-only'); END;
CREATE TRIGGER IF NOT EXISTS credits_entitlements_no_update BEFORE UPDATE ON credits_entitlements
BEGIN SELECT RAISE(ABORT, 'credits_entitlements is append-only'); END;
CREATE TRIGGER IF NOT EXISTS credits_entitlements_no_delete BEFORE DELETE ON credits_entitlements
BEGIN SELECT RAISE(ABORT, 'credits_entitlements is append-only'); END;
CREATE TRIGGER IF NOT EXISTS credits_holds_no_delete BEFORE DELETE ON credits_holds
BEGIN SELECT RAISE(ABORT, 'credits_holds are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS credits_holds_settle_once BEFORE UPDATE ON credits_holds
WHEN OLD.status <> 'reserved' OR NEW.status = 'reserved'
  OR NEW.id IS NOT OLD.id OR NEW.holder IS NOT OLD.holder OR NEW.guest IS NOT OLD.guest
  OR NEW.feature IS NOT OLD.feature OR NEW.units IS NOT OLD.units OR NEW.day IS NOT OLD.day
  OR NEW.created_ms IS NOT OLD.created_ms OR NEW.expires_ms IS NOT OLD.expires_ms
BEGIN SELECT RAISE(ABORT, 'credits hold is settled or immutable'); END;
