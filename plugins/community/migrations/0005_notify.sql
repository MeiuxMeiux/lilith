-- Community v5 (N7-08 notifications and digests). Additive only: new tables, no DELETE.
-- One row per (member, comment, kind): re-delivery after an edit or approval is a no-op.
-- Mark-read sets read_at; rows are never deleted. digest = 1 only when the member's
-- prefs were in-site+digest WITH confirmed consent at creation; digested_at marks a send.
CREATE TABLE IF NOT EXISTS community_notifications (
    id TEXT PRIMARY KEY,
    member_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('reply', 'mention')),
    comment_id TEXT NOT NULL REFERENCES community_comments (id),
    actor_id TEXT NOT NULL,
    node_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    read_at INTEGER,
    digest INTEGER NOT NULL DEFAULT 0 CHECK (digest IN (0, 1)),
    digested_at INTEGER,
    UNIQUE (member_id, comment_id, kind)
);
CREATE INDEX IF NOT EXISTS community_notifications_member
    ON community_notifications (member_id, read_at);
CREATE INDEX IF NOT EXISTS community_notifications_digest
    ON community_notifications (digest, digested_at);
-- Per-member prefs; no row = in-site. consent = 1 only after the member confirmed the
-- digest (consent_at = when); unconfirmed members are never queued for a digest.
CREATE TABLE IF NOT EXISTS community_notify_prefs (
    member_id TEXT PRIMARY KEY,
    mode TEXT NOT NULL CHECK (mode IN ('off', 'site', 'digest')),
    consent INTEGER NOT NULL DEFAULT 0 CHECK (consent IN (0, 1)),
    consent_at INTEGER,
    updated_at INTEGER NOT NULL
);
