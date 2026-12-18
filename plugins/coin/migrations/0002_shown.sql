-- Coin v2 (DS-95). Additive: a coin can be hidden from the site without losing its row.
ALTER TABLE coin_coins ADD COLUMN shown INTEGER NOT NULL DEFAULT 1;
