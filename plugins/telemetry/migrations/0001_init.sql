-- Telemetry v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and
-- index starts with "telemetry_". Later changes go in new numbered files.
-- No IP, user agent or free-text column exists anywhere, by design.
-- Daily aggregates: one row per (day, install hash, event, canonical props). day =
-- days since the Unix epoch (UTC). Forget = DELETE ... WHERE install_hash = ? only.
CREATE TABLE IF NOT EXISTS telemetry_daily (
    day INTEGER NOT NULL,
    install_hash TEXT NOT NULL,
    name TEXT NOT NULL,
    props_json TEXT NOT NULL,
    count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, install_hash, name, props_json)
);
CREATE INDEX IF NOT EXISTS telemetry_daily_install ON telemetry_daily (install_hash);
-- Dropped events, counted per day and reason ("undeclared", "bad_prop"); no payload.
CREATE TABLE IF NOT EXISTS telemetry_rejected (
    day INTEGER NOT NULL,
    reason TEXT NOT NULL,
    count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, reason)
);
-- One HMAC salt per week (week = day / 7). Blanked by UPDATE (salt = NULL) once
-- 8 days old, so older hashes can no longer be linked to an install id.
CREATE TABLE IF NOT EXISTS telemetry_salts (
    week INTEGER PRIMARY KEY,
    salt BLOB,
    created_day INTEGER NOT NULL
);
