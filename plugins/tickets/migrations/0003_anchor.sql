-- Tickets v3 (feedback kit): a pinned spot on the page a ticket is about. Additive only.
-- Append-only like the event log: re-pinning inserts a new row and the newest one wins,
-- so no row is ever replaced. selector is a plain CSS path (checked in src/anchor.rs),
-- x_pct / y_pct place the pin on the page when the selector no longer matches.
CREATE TABLE IF NOT EXISTS tickets_anchors (
    id INTEGER PRIMARY KEY,
    ticket_id TEXT NOT NULL REFERENCES tickets_tickets (id),
    x_pct REAL NOT NULL CHECK (x_pct >= 0 AND x_pct <= 100),
    y_pct REAL NOT NULL CHECK (y_pct >= 0 AND y_pct <= 100),
    selector TEXT NOT NULL DEFAULT '',
    viewport TEXT NOT NULL DEFAULT '',
    skin TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tickets_anchors_ticket ON tickets_anchors (ticket_id, id);
