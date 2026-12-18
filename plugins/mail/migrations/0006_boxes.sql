-- Mail v6 (mailboxes): addresses on the product domain, inbound routing by recipient,
-- threads, messages and attachments. Additive only; names start "mail_". mail_inbox keeps
-- every row it ever had and still gets every inbound message; mail_messages links to it.
CREATE TABLE IF NOT EXISTS mail_addresses (
    id INTEGER PRIMARY KEY,
    local_part TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL DEFAULT '',
    mode TEXT NOT NULL DEFAULT 'inbox' CHECK (mode IN ('inbox', 'forward', 'both')),
    signature TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    is_catch_all INTEGER NOT NULL DEFAULT 0 CHECK (is_catch_all IN (0, 1)),
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL
);
-- At most one catch-all address.
CREATE UNIQUE INDEX IF NOT EXISTS mail_addresses_catch_all ON mail_addresses (is_catch_all)
    WHERE is_catch_all = 1;
CREATE TRIGGER IF NOT EXISTS mail_addresses_keep BEFORE DELETE ON mail_addresses
BEGIN SELECT RAISE(ABORT, 'mail addresses are never deleted') WHERE OLD.id IS NOT NULL; END;
-- Per-address scope for mail.read / mail.reply: a principal with no rows for a permission
-- sees every address its role allows; with rows, only the addresses named.
CREATE TABLE IF NOT EXISTS mail_address_grants (
    id INTEGER PRIMARY KEY,
    principal TEXT NOT NULL,
    perm TEXT NOT NULL CHECK (perm IN ('mail.read', 'mail.reply')),
    address_id INTEGER NOT NULL REFERENCES mail_addresses (id),
    created_ms INTEGER NOT NULL,
    UNIQUE (principal, perm, address_id)
);
-- A thread is opened by its first message (origin = that message's provider id).
CREATE TABLE IF NOT EXISTS mail_threads (
    id INTEGER PRIMARY KEY,
    address_id INTEGER NOT NULL REFERENCES mail_addresses (id),
    origin TEXT NOT NULL UNIQUE,
    subject TEXT NOT NULL,
    subject_norm TEXT NOT NULL,
    counterpart TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new', 'open', 'done', 'spam')),
    last_ms INTEGER NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_threads_peer ON mail_threads (address_id, counterpart, last_ms);
CREATE TRIGGER IF NOT EXISTS mail_threads_keep BEFORE DELETE ON mail_threads
BEGIN SELECT RAISE(ABORT, 'mail threads are never deleted') WHERE OLD.id IS NOT NULL; END;
-- One row per message; html_text is the server-side text of the HTML part (no raw HTML).
-- forward_state 'pending' marks a forward/both delivery for the forwarding job.
CREATE TABLE IF NOT EXISTS mail_messages (
    id INTEGER PRIMARY KEY,
    thread_id INTEGER NOT NULL REFERENCES mail_threads (id),
    address_id INTEGER NOT NULL REFERENCES mail_addresses (id),
    inbox_id INTEGER REFERENCES mail_inbox (id),
    direction TEXT NOT NULL CHECK (direction IN ('in', 'out')),
    provider_id TEXT NOT NULL UNIQUE,
    message_id TEXT NOT NULL DEFAULT '',
    in_reply_to TEXT NOT NULL DEFAULT '',
    refs TEXT NOT NULL DEFAULT '',
    from_addr TEXT NOT NULL,
    from_name TEXT NOT NULL DEFAULT '',
    to_addr TEXT NOT NULL,
    cc_addr TEXT NOT NULL DEFAULT '',
    plus_tag TEXT NOT NULL DEFAULT '',
    subject TEXT NOT NULL,
    text_body TEXT NOT NULL,
    html_text TEXT NOT NULL,
    spam_score REAL,
    forward_state TEXT NOT NULL DEFAULT 'none' CHECK (forward_state IN ('none', 'pending')),
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_messages_thread ON mail_messages (thread_id, id);
CREATE INDEX IF NOT EXISTS mail_messages_msgid ON mail_messages (address_id, message_id);
CREATE TRIGGER IF NOT EXISTS mail_messages_keep BEFORE DELETE ON mail_messages
BEGIN SELECT RAISE(ABORT, 'mail messages are never deleted') WHERE OLD.id IS NOT NULL; END;
-- Attachments: typed by their bytes (content_type), never by the sender's claim
-- (declared_type is kept for display only). Refused files keep a row, never bytes.
CREATE TABLE IF NOT EXISTS mail_attachments (
    id INTEGER PRIMARY KEY,
    message_id INTEGER NOT NULL REFERENCES mail_messages (id),
    idx INTEGER NOT NULL,
    name TEXT NOT NULL,
    declared_type TEXT NOT NULL DEFAULT '',
    content_type TEXT NOT NULL DEFAULT '',
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL DEFAULT '',
    storage_key TEXT,
    refused TEXT,
    created_ms INTEGER NOT NULL,
    UNIQUE (message_id, idx)
);
CREATE TRIGGER IF NOT EXISTS mail_attachments_keep BEFORE DELETE ON mail_attachments
BEGIN SELECT RAISE(ABORT, 'mail attachments are never deleted') WHERE OLD.id IS NOT NULL; END;
