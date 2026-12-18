-- Community v3 (N7-02 votes and reactions). Additive only: new tables, no DELETE ever.
-- One row per (target, member): a toggle-off is value = 0, a switch updates the value.
-- shadow = 1: cast while the member was shadow-limited (stored, never counted publicly).
CREATE TABLE IF NOT EXISTS community_votes (
    target_kind TEXT NOT NULL CHECK (target_kind IN ('comment', 'node')),
    target_id TEXT NOT NULL,
    member_id TEXT NOT NULL,
    value INTEGER NOT NULL CHECK (value IN (-1, 0, 1)),
    shadow INTEGER NOT NULL DEFAULT 0 CHECK (shadow IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (target_kind, target_id, member_id)
);
-- One row per (target, member, shortcode); toggling flips active (0/1).
CREATE TABLE IF NOT EXISTS community_reactions (
    target_kind TEXT NOT NULL CHECK (target_kind IN ('comment', 'node')),
    target_id TEXT NOT NULL,
    member_id TEXT NOT NULL,
    code TEXT NOT NULL,
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    shadow INTEGER NOT NULL DEFAULT 0 CHECK (shadow IN (0, 1)),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (target_kind, target_id, member_id, code)
);
-- Cached counters, written in the same transaction as the vote. key: 'up', 'down' or
-- 'r:<shortcode>'. recount() rebuilds them from the rows above.
CREATE TABLE IF NOT EXISTS community_counters (
    target_kind TEXT NOT NULL,
    target_id TEXT NOT NULL,
    key TEXT NOT NULL,
    n INTEGER NOT NULL,
    PRIMARY KEY (target_kind, target_id, key)
);
-- Append-only log of every drift recount() repaired.
CREATE TABLE IF NOT EXISTS community_counter_repairs (
    target_kind TEXT NOT NULL,
    target_id TEXT NOT NULL,
    key TEXT NOT NULL,
    was INTEGER NOT NULL,
    fixed INTEGER NOT NULL,
    at INTEGER NOT NULL
);
