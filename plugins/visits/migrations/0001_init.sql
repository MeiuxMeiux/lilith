-- Visits v1. Additive only; every table starts with "visits_". Later changes go in new
-- numbered files. Aggregates only: no IP, user agent, cookie, full referrer or visitor id.
-- One row per UTC day (days since 1970-01-01) and page, referring host, device class and
-- Accept-Language region; n counts the views.
CREATE TABLE IF NOT EXISTS visits_daily (
    day INTEGER NOT NULL,
    path TEXT NOT NULL,
    ref_host TEXT NOT NULL DEFAULT '',
    device TEXT NOT NULL CHECK (device IN ('desktop', 'mobile', 'tablet')),
    country TEXT NOT NULL DEFAULT 'unknown',
    n INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, path, ref_host, device, country)
);
-- Per day: distinct visitors (n, counted in memory, the set is never written) and views
-- from visitors asking not to be tracked (GPC or DNT), counted here and nowhere else.
CREATE TABLE IF NOT EXISTS visits_uniques (
    day INTEGER PRIMARY KEY,
    n INTEGER NOT NULL DEFAULT 0,
    anon INTEGER NOT NULL DEFAULT 0
);
-- Settings (key -> value); no row = default (retention_days 400).
CREATE TABLE IF NOT EXISTS visits_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
