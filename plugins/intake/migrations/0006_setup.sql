-- Intake v6 (BK-09): booking setup history. Additive only; every name starts "intake_".
-- One row per one-tap switch (or undo) of the booking preset: the product file as it
-- stood after the move (preset id + JSON rules overrides). The current setup is the
-- latest row; with no rows it is the settings `booking` object, else request-confirm.
-- Undo appends the previous row again, so the history is never rewritten. Append-only.
CREATE TABLE IF NOT EXISTS intake_setup (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('switch', 'undo')),
    preset TEXT NOT NULL,
    rules TEXT NOT NULL CHECK (json_valid(rules)),
    actor TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS intake_setup_no_update BEFORE UPDATE ON intake_setup
BEGIN SELECT RAISE(ABORT, 'intake_setup is append-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_setup_no_delete BEFORE DELETE ON intake_setup
BEGIN SELECT RAISE(ABORT, 'intake_setup is append-only'); END;
