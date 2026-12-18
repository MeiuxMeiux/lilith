-- Pricing v1 (W5-01b). Additive only, insert-only revisions: a PUT appends a row and
-- never edits one. The live book is the latest row that still decodes.
-- json holds {"book": PriceBook, "policy": Policy, "expires": {code: unix_ms}}.
CREATE TABLE IF NOT EXISTS pricing_books (
    id TEXT PRIMARY KEY,
    version INTEGER NOT NULL UNIQUE CHECK (version > 0),
    json TEXT NOT NULL,
    author TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS pricing_books_no_update BEFORE UPDATE ON pricing_books
BEGIN SELECT RAISE(ABORT, 'pricing_books is append-only'); END;
CREATE TRIGGER IF NOT EXISTS pricing_books_no_delete BEFORE DELETE ON pricing_books
BEGIN SELECT RAISE(ABORT, 'pricing_books is append-only'); END;
