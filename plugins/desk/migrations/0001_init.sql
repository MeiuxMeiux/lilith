-- Desk (W4-09): stories, their append-only transition log, review locks and draft
-- links. Nothing here is ever deleted: rejected is a state, a released lock expires,
-- a dead link keeps its row with revoked_at set.
CREATE TABLE IF NOT EXISTS desk_stories (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('news', 'feature', 'column', 'opinion', 'guide')),
    origin TEXT NOT NULL CHECK (origin IN ('human', 'machine')),
    state TEXT NOT NULL
        CHECK (state IN ('pitch', 'accepted', 'draft', 'pending', 'published', 'rejected')),
    headline TEXT NOT NULL DEFAULT '',
    byline TEXT NOT NULL DEFAULT '',
    splash TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '[]',
    author TEXT NOT NULL,
    node_id TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    -- Machine drafts are news only.
    CHECK (origin = 'human' OR kind = 'news')
);
CREATE INDEX IF NOT EXISTS desk_stories_state ON desk_stories (state, updated_at);
CREATE TABLE IF NOT EXISTS desk_transitions (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    story_id TEXT NOT NULL,
    action TEXT NOT NULL,
    from_state TEXT NOT NULL,
    to_state TEXT NOT NULL,
    actor TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS desk_transitions_story ON desk_transitions (story_id, seq);
CREATE TABLE IF NOT EXISTS desk_locks (
    story_id TEXT PRIMARY KEY,
    holder TEXT NOT NULL,
    expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS desk_links (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    revoked_at INTEGER
);
CREATE INDEX IF NOT EXISTS desk_links_story ON desk_links (story_id);
