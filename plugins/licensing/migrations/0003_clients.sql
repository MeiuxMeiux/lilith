-- Y16-01 clients registry. Additive only; nothing here is ever updated or deleted.
-- A client is an id plus revision rows: the newest revision is the client as it is now,
-- and the revision list is its activity timeline. Names are private (admin API only).
CREATE TABLE IF NOT EXISTS licensing_clients (
    client_id TEXT PRIMARY KEY,
    created_at INTEGER NOT NULL
);
-- keys_slot is a vault slot NAME (never a value); key_id links one licence key.
CREATE TABLE IF NOT EXISTS licensing_client_revs (
    id INTEGER PRIMARY KEY,
    client_id TEXT NOT NULL REFERENCES licensing_clients (client_id),
    name TEXT NOT NULL,
    plan TEXT NOT NULL,
    skin TEXT NOT NULL,
    brand TEXT NOT NULL,
    keys_slot TEXT NOT NULL,
    channel TEXT NOT NULL,
    key_id TEXT REFERENCES licensing_keys (key_id),
    actor TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS licensing_client_revs_client ON licensing_client_revs (client_id, id);
