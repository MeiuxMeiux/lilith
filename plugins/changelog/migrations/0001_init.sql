-- Changelog v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and
-- index starts with "changelog_". Later changes go in new numbered files.
-- Releases: one per version tag, plus the 'unreleased' bucket. Draft until published.
CREATE TABLE IF NOT EXISTS changelog_releases (
    version TEXT PRIMARY KEY,
    sort_key TEXT NOT NULL,
    date TEXT NOT NULL DEFAULT '',
    published_at INTEGER,
    updated_at INTEGER NOT NULL
);
-- Entries: one per changelog-worthy commit; id = short commit hash. Regenerate never
-- deletes: an entry missing from the new input is marked superseded. gen = the
-- regeneration that last saw it.
CREATE TABLE IF NOT EXISTS changelog_entries (
    id TEXT PRIMARY KEY,
    release TEXT NOT NULL REFERENCES changelog_releases (version),
    kind TEXT NOT NULL CHECK (kind IN ('breaking', 'feat', 'fix', 'perf')),
    scope TEXT NOT NULL DEFAULT '',
    text TEXT NOT NULL,
    cards TEXT NOT NULL DEFAULT '',
    seq INTEGER NOT NULL,
    superseded INTEGER NOT NULL DEFAULT 0,
    gen INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS changelog_entries_release ON changelog_entries (release, seq);
-- Hand edits keyed by entry id; regeneration never touches this table.
CREATE TABLE IF NOT EXISTS changelog_overrides (
    entry_id TEXT PRIMARY KEY REFERENCES changelog_entries (id),
    text TEXT,
    hidden INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
