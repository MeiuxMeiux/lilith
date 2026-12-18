-- Mail v3 (M8-04): lists, subscribers, consent. Additive only; names start "mail_".
-- Emails are stored only as ciphertext (Sealer) plus a keyed lookup hash; nothing here
-- is ever deleted. Unsubscribe is a status change plus a consent row.
CREATE TABLE IF NOT EXISTS mail_lists (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS mail_lists_keep BEFORE DELETE ON mail_lists
BEGIN SELECT RAISE(ABORT, 'mail lists are never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TABLE IF NOT EXISTS mail_subscribers (
    id INTEGER PRIMARY KEY,
    lookup TEXT NOT NULL UNIQUE,
    email_ct BLOB NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS mail_subscribers_keep BEFORE DELETE ON mail_subscribers
BEGIN SELECT RAISE(ABORT, 'mail subscribers are never deleted') WHERE OLD.id IS NOT NULL; END;
-- One row per (list, subscriber). The opt-in token is stored only as its SHA-256.
CREATE TABLE IF NOT EXISTS mail_subscriptions (
    id INTEGER PRIMARY KEY,
    list_id INTEGER NOT NULL REFERENCES mail_lists (id),
    sub_id INTEGER NOT NULL REFERENCES mail_subscribers (id),
    status TEXT NOT NULL CHECK (status IN ('pending', 'confirmed', 'unsubscribed')),
    optin_hash TEXT,
    optin_exp_ms INTEGER,
    optin_used_ms INTEGER,
    updated_ms INTEGER NOT NULL,
    UNIQUE (list_id, sub_id)
);
CREATE INDEX IF NOT EXISTS mail_subscriptions_optin ON mail_subscriptions (optin_hash);
CREATE INDEX IF NOT EXISTS mail_subscriptions_list ON mail_subscriptions (list_id, status);
CREATE TRIGGER IF NOT EXISTS mail_subscriptions_keep BEFORE DELETE ON mail_subscriptions
BEGIN SELECT RAISE(ABORT, 'mail subscriptions are never deleted') WHERE OLD.id IS NOT NULL; END;
-- Append-only consent log: what happened, when, from where (keyed ip hash, never the ip).
CREATE TABLE IF NOT EXISTS mail_consent (
    id INTEGER PRIMARY KEY,
    sub_id INTEGER NOT NULL REFERENCES mail_subscribers (id),
    list_id INTEGER REFERENCES mail_lists (id),
    action TEXT NOT NULL CHECK (action IN ('subscribe', 'confirm', 'unsubscribe', 'export')),
    source TEXT NOT NULL,
    ip_hash TEXT,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_consent_sub ON mail_consent (sub_id, id);
CREATE TRIGGER IF NOT EXISTS mail_consent_keep BEFORE DELETE ON mail_consent
BEGIN SELECT RAISE(ABORT, 'mail consent rows are never deleted') WHERE OLD.id IS NOT NULL; END;
CREATE TRIGGER IF NOT EXISTS mail_consent_frozen BEFORE UPDATE ON mail_consent
BEGIN SELECT RAISE(ABORT, 'mail consent is append-only') WHERE OLD.id IS NOT NULL; END;
