-- Intake v4 (BK-06): corrections. Additive only; every name starts "intake_".
-- A request row never changes its span or details (0003 trigger). A reschedule or edit
-- supersedes it: the old row is cancelled, a new row (source "change:<old id>") takes
-- its status, and one row here records both ids, what changed (lines = JSON list of
-- {field, from, to}), who, and until when it can be undone. Undo is another row here.
CREATE TABLE IF NOT EXISTS intake_changes (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('reschedule', 'edit', 'undo')),
    from_id TEXT NOT NULL REFERENCES intake_requests (id),
    to_id TEXT NOT NULL REFERENCES intake_requests (id),
    prior TEXT NOT NULL,
    lines TEXT NOT NULL,
    actor TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    undo_until_ms INTEGER NOT NULL DEFAULT 0,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS intake_changes_from ON intake_changes (from_id, seq);
CREATE INDEX IF NOT EXISTS intake_changes_to ON intake_changes (to_id, seq);
CREATE TRIGGER IF NOT EXISTS intake_changes_no_update BEFORE UPDATE ON intake_changes
BEGIN SELECT RAISE(ABORT, 'intake_changes is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_changes_no_delete BEFORE DELETE ON intake_changes
BEGIN SELECT RAISE(ABORT, 'intake_changes is append-only'); END;
