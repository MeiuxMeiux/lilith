-- W7-06 channels outbox. Recipient and body are sealed by the host's sealer (never plain);
-- a row is never deleted: sent, held and failed rows stay as history.
CREATE TABLE channels_outbox (
  id           INTEGER PRIMARY KEY,
  channel      TEXT NOT NULL,
  to_sealed    BLOB NOT NULL,
  to_group     INTEGER NOT NULL DEFAULT 0,
  body_sealed  BLOB NOT NULL, -- the whole Reply (text, choices, pictures) as sealed JSON
  status       TEXT NOT NULL DEFAULT 'queued'
               CHECK (status IN ('queued', 'sending', 'sent', 'held', 'failed')),
  parts_sent   INTEGER NOT NULL DEFAULT 0,
  attempts     INTEGER NOT NULL DEFAULT 0,
  due_ms       INTEGER NOT NULL,
  last_error   TEXT NOT NULL DEFAULT '',
  external_id  TEXT NOT NULL DEFAULT '',
  created_ms   INTEGER NOT NULL,
  updated_ms   INTEGER NOT NULL
);
CREATE INDEX channels_outbox_due ON channels_outbox (status, due_ms);
