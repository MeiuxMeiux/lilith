-- Intake v2 (W5-07b). Additive only. Quote links: the client sees a random 128-bit
-- token once; only its SHA-256 (hex) is stored. One link per quote revision, insert-only.
CREATE TABLE IF NOT EXISTS intake_quote_tokens (
    hash TEXT PRIMARY KEY,
    quote_id TEXT NOT NULL UNIQUE REFERENCES intake_quotes (id),
    inquiry_id TEXT NOT NULL REFERENCES intake_inquiries (id),
    created_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS intake_quote_tokens_no_update BEFORE UPDATE ON intake_quote_tokens
BEGIN SELECT RAISE(ABORT, 'intake_quote_tokens is insert-only'); END;
CREATE TRIGGER IF NOT EXISTS intake_quote_tokens_no_delete BEFORE DELETE ON intake_quote_tokens
BEGIN SELECT RAISE(ABORT, 'intake_quote_tokens is insert-only'); END;
