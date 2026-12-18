-- Genart v2 (G9-02). Additive only. Results of paid calls keyed by the sha256 of the
-- request (kind, provider, model, prompt, params; never the clock), so an identical
-- request is served from here at $0. The prompt itself is not stored.
CREATE TABLE IF NOT EXISTS genart_results (
    id INTEGER PRIMARY KEY,
    request_sha256 TEXT NOT NULL,
    kind TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    output TEXT NOT NULL,
    cost_micro_usd INTEGER NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS genart_results_request ON genart_results (request_sha256);
CREATE TRIGGER IF NOT EXISTS genart_results_no_update BEFORE UPDATE ON genart_results
BEGIN SELECT RAISE(ABORT, 'genart_results is append-only') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS genart_results_no_delete BEFORE DELETE ON genart_results
BEGIN SELECT RAISE(ABORT, 'genart_results is append-only') WHERE OLD.id IS NOT NULL; END;
