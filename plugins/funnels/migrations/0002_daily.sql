-- Funnels v2 (F8-07). Additive only. Daily counts per step and variant, aggregates
-- only: no visitor id, IP or user agent. variant_id '' is the anonymous total (GPC/DNT
-- visitors, never split by variant). event is 'view' (a step page served) or 'lead'
-- (a new sign-up on a capture step).
CREATE TABLE IF NOT EXISTS funnels_daily (
    day INTEGER NOT NULL,
    step_id TEXT NOT NULL,
    variant_id TEXT NOT NULL DEFAULT '',
    event TEXT NOT NULL CHECK (event IN ('view', 'lead')),
    n INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, step_id, variant_id, event)
);
