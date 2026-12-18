-- Roadmap v2. Additive only. A request filed from another plugin's record (e.g. a
-- ticket of kind idea) keeps its origin key here, so the same record never makes a
-- second request and the host can show the linked item and its votes. Never deleted.
CREATE TABLE IF NOT EXISTS roadmap_origins (
    origin TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES roadmap_items (id),
    created_at INTEGER NOT NULL
);
