-- Media v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and index
-- starts with "media_". Later changes go in new numbered files. Nothing is ever deleted:
-- retiring an item sets retired_at, its objects stay in the manifest.
CREATE TABLE IF NOT EXISTS media_items (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('image', 'audio', 'file')),
    mime TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    alt TEXT NOT NULL DEFAULT '',
    credit TEXT NOT NULL DEFAULT '',
    licence TEXT NOT NULL DEFAULT '',
    source_url TEXT NOT NULL DEFAULT '',
    consent TEXT NOT NULL CHECK (consent IN ('owner_supplied', 'owner_ok', 'ours', 'generated')),
    has_person INTEGER NOT NULL DEFAULT 0 CHECK (has_person IN (0, 1)),
    focal_x REAL NOT NULL DEFAULT 0.5 CHECK (focal_x BETWEEN 0 AND 1),
    focal_y REAL NOT NULL DEFAULT 0.5 CHECK (focal_y BETWEEN 0 AND 1),
    colour TEXT NOT NULL DEFAULT '',
    placeholder BLOB,
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    retired_at INTEGER,
    -- The portrait rule: a generated picture never shows a person.
    CHECK (NOT (consent = 'generated' AND has_person = 1))
);
CREATE INDEX IF NOT EXISTS media_items_sha ON media_items (sha256);
-- One row per stored object of an item: "orig.<ext>" and "<width>.<ext>".
CREATE TABLE IF NOT EXISTS media_variants (
    item_id TEXT NOT NULL REFERENCES media_items (id),
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    bytes INTEGER NOT NULL,
    object_key TEXT NOT NULL,
    PRIMARY KEY (item_id, name)
);
-- Where an item is used (owner = "<plugin>:<kind>:<key>"); published = 1 makes it public.
CREATE TABLE IF NOT EXISTS media_uses (
    item_id TEXT NOT NULL REFERENCES media_items (id),
    owner TEXT NOT NULL,
    published INTEGER NOT NULL DEFAULT 0 CHECK (published IN (0, 1)),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (item_id, owner)
);
CREATE INDEX IF NOT EXISTS media_uses_owner ON media_uses (owner);
