-- Genart v1 (G9-01). Additive only; every table, index and trigger starts with "genart_".
-- Model lists: one append-only snapshot per provider per UTC day (prices in nano-USD).
CREATE TABLE IF NOT EXISTS genart_model_snapshots (
    id INTEGER PRIMARY KEY,
    provider TEXT NOT NULL,
    utc_day INTEGER NOT NULL,
    fetched_ms INTEGER NOT NULL,
    models TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS genart_model_snapshots_day ON genart_model_snapshots (provider, utc_day);
CREATE TRIGGER IF NOT EXISTS genart_model_snapshots_no_update BEFORE UPDATE ON genart_model_snapshots
BEGIN SELECT RAISE(ABORT, 'genart_model_snapshots is append-only') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS genart_model_snapshots_no_delete BEFORE DELETE ON genart_model_snapshots
BEGIN SELECT RAISE(ABORT, 'genart_model_snapshots is append-only') WHERE OLD.id IS NOT NULL; END;
-- Provider calls: prompt and output as sha256 + byte size only, never text or keys.
CREATE TABLE IF NOT EXISTS genart_calls (
    id INTEGER PRIMARY KEY,
    at_ms INTEGER NOT NULL,
    provider TEXT NOT NULL,
    kind TEXT NOT NULL,
    model TEXT NOT NULL,
    estimate_micro_usd INTEGER NOT NULL,
    prompt_sha256 TEXT NOT NULL,
    prompt_len INTEGER NOT NULL,
    output_sha256 TEXT,
    output_len INTEGER,
    status INTEGER,
    outcome TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS genart_calls_at ON genart_calls (at_ms);
CREATE TRIGGER IF NOT EXISTS genart_calls_no_update BEFORE UPDATE ON genart_calls
BEGIN SELECT RAISE(ABORT, 'genart_calls is append-only') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS genart_calls_no_delete BEFORE DELETE ON genart_calls
BEGIN SELECT RAISE(ABORT, 'genart_calls is append-only') WHERE OLD.id IS NOT NULL; END;
