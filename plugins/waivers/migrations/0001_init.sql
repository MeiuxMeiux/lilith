-- Waivers v1. Additive only; every object starts with "waivers_". Versions, signatures,
-- revocations, attestations, verifications and the evidence chain are insert-only.
CREATE TABLE IF NOT EXISTS waivers_docs (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    require_latest INTEGER NOT NULL DEFAULT 1,
    created_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS waivers_versions (
    doc TEXT NOT NULL REFERENCES waivers_docs(id),
    n INTEGER NOT NULL,
    body_md TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    published_ms INTEGER NOT NULL,
    valid_days INTEGER,
    season_end_ms INTEGER,
    by_user TEXT NOT NULL,
    PRIMARY KEY (doc, n),
    CHECK ((valid_days IS NULL) <> (season_end_ms IS NULL))
);
CREATE TABLE IF NOT EXISTS waivers_signatures (
    id TEXT PRIMARY KEY,
    doc TEXT NOT NULL,
    n INTEGER NOT NULL,
    signer_user TEXT NOT NULL,
    dependent_id TEXT NOT NULL,
    typed_name TEXT NOT NULL,
    sig_path TEXT NOT NULL,
    ip_hash TEXT NOT NULL,
    ua_hash TEXT NOT NULL,
    signed_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    pdf_key TEXT NOT NULL,
    pdf_sha256 TEXT NOT NULL,
    FOREIGN KEY (doc, n) REFERENCES waivers_versions(doc, n)
);
CREATE INDEX IF NOT EXISTS waivers_signatures_dep ON waivers_signatures (dependent_id, doc);
CREATE TABLE IF NOT EXISTS waivers_revocations (
    signature TEXT PRIMARY KEY REFERENCES waivers_signatures(id),
    by_user TEXT NOT NULL,
    reason TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS waivers_attestations (
    id TEXT PRIMARY KEY,
    dependent_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    field_value TEXT NOT NULL,
    attested_by TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS waivers_attestations_dep ON waivers_attestations (dependent_id, kind);
CREATE TABLE IF NOT EXISTS waivers_verifications (
    attestation TEXT PRIMARY KEY REFERENCES waivers_attestations(id),
    verified_by TEXT NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS waivers_evidence (
    seq INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    ref TEXT NOT NULL,
    body_sha256 TEXT NOT NULL,
    at_ms INTEGER NOT NULL,
    prev TEXT NOT NULL,
    hash TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS waivers_salt (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    salt TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS waivers_docs_setting_only BEFORE UPDATE ON waivers_docs
WHEN NEW.id IS NOT OLD.id OR NEW.slug IS NOT OLD.slug OR NEW.created_ms IS NOT OLD.created_ms
BEGIN SELECT RAISE(ABORT, 'only a waivers doc title or setting may change'); END;
CREATE TRIGGER IF NOT EXISTS waivers_docs_no_delete BEFORE DELETE ON waivers_docs
BEGIN SELECT RAISE(ABORT, 'waivers_docs are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS waivers_versions_no_update BEFORE UPDATE ON waivers_versions
BEGIN SELECT RAISE(ABORT, 'waivers_versions is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_versions_no_delete BEFORE DELETE ON waivers_versions
BEGIN SELECT RAISE(ABORT, 'waivers_versions is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_signatures_no_update BEFORE UPDATE ON waivers_signatures
BEGIN SELECT RAISE(ABORT, 'waivers_signatures is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_signatures_no_delete BEFORE DELETE ON waivers_signatures
BEGIN SELECT RAISE(ABORT, 'waivers_signatures is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_revocations_no_update BEFORE UPDATE ON waivers_revocations
BEGIN SELECT RAISE(ABORT, 'waivers_revocations is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_revocations_no_delete BEFORE DELETE ON waivers_revocations
BEGIN SELECT RAISE(ABORT, 'waivers_revocations is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_attestations_no_update BEFORE UPDATE ON waivers_attestations
BEGIN SELECT RAISE(ABORT, 'waivers_attestations is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_attestations_no_delete BEFORE DELETE ON waivers_attestations
BEGIN SELECT RAISE(ABORT, 'waivers_attestations is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_verifications_no_update BEFORE UPDATE ON waivers_verifications
BEGIN SELECT RAISE(ABORT, 'waivers_verifications is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_verifications_no_delete BEFORE DELETE ON waivers_verifications
BEGIN SELECT RAISE(ABORT, 'waivers_verifications is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_evidence_no_update BEFORE UPDATE ON waivers_evidence
BEGIN SELECT RAISE(ABORT, 'waivers_evidence is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_evidence_no_delete BEFORE DELETE ON waivers_evidence
BEGIN SELECT RAISE(ABORT, 'waivers_evidence is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_salt_no_update BEFORE UPDATE ON waivers_salt
BEGIN SELECT RAISE(ABORT, 'waivers_salt is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS waivers_salt_no_delete BEFORE DELETE ON waivers_salt
BEGIN SELECT RAISE(ABORT, 'waivers_salt is insert-only'); END;
