-- Waivers v2. Additive only. Drafts: a version written but not yet published (the admin
-- panel publishes a draft by number, with a passkey step-up); publishing copies it into
-- waivers_versions under the same n. Attestation settings per document: the newest row
-- wins (insert-only history). Initials on key clauses ride on the signature row.
CREATE TABLE IF NOT EXISTS waivers_drafts (
    doc TEXT NOT NULL REFERENCES waivers_docs(id),
    n INTEGER NOT NULL,
    body_md TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    valid_days INTEGER,
    season_end_ms INTEGER,
    by_user TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    PRIMARY KEY (doc, n),
    CHECK ((valid_days IS NULL) <> (season_end_ms IS NULL))
);
CREATE TABLE IF NOT EXISTS waivers_attest_cfg (
    seq INTEGER PRIMARY KEY,
    doc TEXT NOT NULL REFERENCES waivers_docs(id),
    kind TEXT NOT NULL,
    field_label TEXT NOT NULL,
    help TEXT NOT NULL,
    required INTEGER NOT NULL,
    by_user TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
ALTER TABLE waivers_signatures ADD COLUMN initials TEXT NOT NULL DEFAULT '{}';
CREATE TRIGGER IF NOT EXISTS waivers_drafts_no_update BEFORE UPDATE ON waivers_drafts
BEGIN SELECT RAISE(ABORT, 'waivers_drafts is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_drafts_no_delete BEFORE DELETE ON waivers_drafts
BEGIN SELECT RAISE(ABORT, 'waivers_drafts is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_attest_cfg_no_update BEFORE UPDATE ON waivers_attest_cfg
BEGIN SELECT RAISE(ABORT, 'waivers_attest_cfg is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_attest_cfg_no_delete BEFORE DELETE ON waivers_attest_cfg
BEGIN SELECT RAISE(ABORT, 'waivers_attest_cfg is insert-only'); END;
