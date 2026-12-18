-- Community v4 (N7-03 polls). Additive only: new tables, no DELETE ever.
-- A poll is a content block referenced by id; options is a JSON array of strings.
CREATE TABLE IF NOT EXISTS community_polls (
    id TEXT PRIMARY KEY,
    node_id TEXT NOT NULL,
    question TEXT NOT NULL,
    options TEXT NOT NULL,
    max_picks INTEGER NOT NULL CHECK (max_picks >= 1),
    closes_at INTEGER,
    visibility TEXT NOT NULL CHECK (visibility IN ('always', 'after_vote', 'after_close')),
    voters TEXT NOT NULL CHECK (voters IN ('member', 'guest')),
    allow_change INTEGER NOT NULL CHECK (allow_change IN (0, 1)),
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
-- One ballot per (poll, voter); a change UPDATEs picks (JSON array of option indexes).
-- shadow = 1: cast while shadow-limited (stored, never counted).
CREATE TABLE IF NOT EXISTS community_poll_ballots (
    poll_id TEXT NOT NULL,
    voter_kind TEXT NOT NULL CHECK (voter_kind IN ('member', 'guest')),
    voter_id TEXT NOT NULL,
    picks TEXT NOT NULL,
    shadow INTEGER NOT NULL DEFAULT 0 CHECK (shadow IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (poll_id, voter_kind, voter_id)
);
-- Cached per-option counts, moved in the ballot transaction; recount() rebuilds them
-- from the ballots and logs each repair to community_counter_repairs (kind 'poll').
CREATE TABLE IF NOT EXISTS community_poll_counts (
    poll_id TEXT NOT NULL,
    option INTEGER NOT NULL,
    n INTEGER NOT NULL,
    PRIMARY KEY (poll_id, option)
);
