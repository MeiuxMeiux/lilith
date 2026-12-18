-- Events v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and index
-- starts with "events_". Later changes go in new numbered files. Times are UTC epoch
-- milliseconds; tz is the IANA zone the event happens in (local dates, past/upcoming).
CREATE TABLE IF NOT EXISTS events_venues (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    city TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    url TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS events_items (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('gig', 'radio', 'residency', 'private')),
    starts_at INTEGER NOT NULL,
    ends_at INTEGER,
    tz TEXT NOT NULL DEFAULT 'UTC',
    venue_id TEXT REFERENCES events_venues (id),
    city TEXT NOT NULL DEFAULT '',
    ticket_url TEXT NOT NULL DEFAULT '',
    flyer_media_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'announced', 'cancelled', 'past')),
    public INTEGER NOT NULL DEFAULT 0 CHECK (public IN (0, 1)),
    notes_private TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS events_items_public ON events_items (public, status, starts_at);
