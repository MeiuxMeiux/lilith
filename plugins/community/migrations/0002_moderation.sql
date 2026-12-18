-- Community v2 (N7-04 moderation). Additive only: new columns and new tables.
-- Hide is a status change (hidden_at); nothing is deleted. A comment posted while its
-- author was shadow-limited keeps shadow = 1 (seen by its author and moderators only).
ALTER TABLE community_comments ADD COLUMN hidden_at INTEGER;
ALTER TABLE community_comments ADD COLUMN shadow INTEGER NOT NULL DEFAULT 0;
-- Member reports: one per member per comment; resolving sets resolved_at.
CREATE TABLE IF NOT EXISTS community_flags (
    comment_id TEXT NOT NULL REFERENCES community_comments (id),
    member_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    resolved_at INTEGER,
    PRIMARY KEY (comment_id, member_id)
);
CREATE INDEX IF NOT EXISTS community_flags_open ON community_flags (resolved_at);
-- Bans and shadow limits, append-only: the newest row per (member, kind) decides.
-- active = 1 imposes (until expires_at, NULL = no expiry); active = 0 lifts.
CREATE TABLE IF NOT EXISTS community_sanctions (
    id TEXT PRIMARY KEY,
    member_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('ban', 'shadow')),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    expires_at INTEGER,
    actor_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS community_sanctions_member
    ON community_sanctions (member_id, kind);
