-- Dantalion v3 (W7-02). Additive only. Entities are named FTS5 queries; labels are
-- keyed (item, entity, labeller, model) so a rerun finds its cached row and costs
-- nothing; `human` = 1 marks a person's label, which outranks any model label.
CREATE TABLE IF NOT EXISTS dantalion_entities (
    name TEXT PRIMARY KEY,
    terms TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS dantalion_labels (
    item_id TEXT NOT NULL,
    entity TEXT NOT NULL,
    labeller TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    label TEXT NOT NULL CHECK (label IN ('pos', 'neg', 'neu')),
    human INTEGER NOT NULL DEFAULT 0 CHECK (human IN (0, 1)),
    cost_micros INTEGER NOT NULL DEFAULT 0,
    at INTEGER NOT NULL,
    PRIMARY KEY (item_id, entity, labeller, model)
);
CREATE INDEX IF NOT EXISTS dantalion_labels_entity ON dantalion_labels (entity, item_id);
