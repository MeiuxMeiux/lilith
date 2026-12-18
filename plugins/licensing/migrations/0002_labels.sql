-- Labels: a private note per key for the owner's list ("Studio order, spring"). Append
-- only; the newest row is the label. Never in a lease, never shown to the customer.
CREATE TABLE IF NOT EXISTS licensing_labels (
    id INTEGER PRIMARY KEY,
    key_id TEXT NOT NULL REFERENCES licensing_keys (key_id),
    label TEXT NOT NULL,
    actor TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS licensing_labels_key ON licensing_labels (key_id, id);
