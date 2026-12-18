-- Funnels v1. Additive only; every table starts with "funnels_". Later changes go in
-- new numbered files. No IP, user agent or plaintext address is ever stored.
CREATE TABLE IF NOT EXISTS funnels_funnels (
    id TEXT PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
-- Ordered steps; pos is 0-based and dense, kinds follow landing < capture < thank_you
-- < download (the code checks the order).
CREATE TABLE IF NOT EXISTS funnels_steps (
    id TEXT PRIMARY KEY,
    funnel_id TEXT NOT NULL,
    pos INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('landing', 'capture', 'thank_you', 'download')),
    UNIQUE (funnel_id, pos)
);
-- Weighted variants of a step. Only live variants with weight > 0 are assigned.
CREATE TABLE IF NOT EXISTS funnels_variants (
    id TEXT PRIMARY KEY,
    step_id TEXT NOT NULL,
    label TEXT NOT NULL,
    weight INTEGER NOT NULL CHECK (weight BETWEEN 0 AND 1000),
    state TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'live')),
    body TEXT NOT NULL DEFAULT '{}'
);
-- Leads: the address sealed by the host vault, a keyed MAC for duplicates, and a mask
-- for lists. consent is the exact text the visitor agreed to.
CREATE TABLE IF NOT EXISTS funnels_leads (
    id TEXT PRIMARY KEY,
    funnel_id TEXT NOT NULL,
    variant_id TEXT,
    email_sealed BLOB NOT NULL,
    email_mac BLOB NOT NULL,
    email_masked TEXT NOT NULL,
    consent TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'contacted', 'won', 'lost')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (funnel_id, email_mac)
);
CREATE INDEX IF NOT EXISTS funnels_variants_step ON funnels_variants (step_id);
CREATE INDEX IF NOT EXISTS funnels_leads_funnel ON funnels_leads (funnel_id, created_at);
