-- Coin v1. Additive only; every table and index starts with "coin_".
-- One row per coin. `token` is a vault NAME (never a value); NULL = show-only.
CREATE TABLE IF NOT EXISTS coin_coins (
    slug TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    provider TEXT NOT NULL,
    key_id INTEGER NOT NULL,
    key_slug TEXT NOT NULL,
    token TEXT,
    front TEXT,
    back TEXT,
    destination TEXT NOT NULL,
    updated_by TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
-- Every repoint the provider confirmed, oldest first. Rows are never removed.
CREATE TABLE IF NOT EXISTS coin_repoints (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL,
    old TEXT NOT NULL,
    new TEXT NOT NULL,
    actor TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS coin_repoints_slug ON coin_repoints (slug, id);
