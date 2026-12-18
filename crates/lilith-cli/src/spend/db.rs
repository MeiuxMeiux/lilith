//! The product ledger: `<data_dir>/<database>` from lilith.toml (the doctor/dev
//! convention), ledger migrations applied (additive; snapshot first), read-only queries.

use crate::contract::{Exit, Fail};
use crate::doctor::product_config;
use lilith_ledger::{Period, StoreLedger};
use lilith_store::{Store, Ulid};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Open the ledger of the product whose config is `cfg` (default `lilith.toml`).
pub fn open(cfg: Option<&Path>) -> Result<(Store, PathBuf), Fail> {
    let cfg = cfg.unwrap_or(Path::new("lilith.toml"));
    let loaded = product_config(cfg)
        .map_err(|e| Fail::new(Exit::Usage, format!("{}: {e}", cfg.display())))?
        .ok_or_else(|| {
            Fail::new(Exit::Usage, format!("{} not found", cfg.display()))
                .instruct("run inside a product repo, or pass --config <lilith.toml>")
        })?;
    let db = loaded.data.database();
    if let Some(dir) = db.parent() {
        std::fs::create_dir_all(dir).map_err(|e| internal(&dir.display(), e))?;
    }
    lilith_ledger::install(&db).map_err(|e| internal(&db.display(), e))?;
    let store = Store::open(&db).map_err(|e| internal(&db.display(), e))?;
    Ok((store, db))
}

pub fn internal(what: &dyn std::fmt::Display, e: impl std::fmt::Display) -> Fail {
    Fail::new(Exit::Internal, format!("{what}: {e}"))
}

/// One hold row: (units, reserved micros, item, status).
pub fn hold(store: &Store, id: Ulid) -> Result<Option<(u64, u64, String, String)>, Fail> {
    let q = "SELECT units, reserved_micros, provider, status FROM ledger_entries WHERE id = ?1";
    let row = store
        .read(|t| t.opt::<(i64, i64, String, String)>(q, [id]))
        .map_err(|e| internal(&"ledger", e))?;
    Ok(row.map(|(u, r, p, s)| (u as u64, r as u64, p, s)))
}

/// The first (by insertion order) live row charged under `key`: (id, micros, status).
/// Insertion is serialized by the ledger's `BEGIN IMMEDIATE`, so rowid order is truth.
pub fn first_for(store: &Store, key: &str) -> Result<Option<(Ulid, u64, String)>, Fail> {
    let q = "SELECT id, micros, status FROM ledger_entries
             WHERE plugin = ?1 AND status <> 'released' ORDER BY rowid LIMIT 1";
    let row = store
        .read(|t| t.opt::<(Ulid, i64, String)>(q, [key]))
        .map_err(|e| internal(&"ledger", e))?;
    Ok(row.map(|(id, m, s)| (id, m as u64, s)))
}

/// Scopes worth showing: the paid sources plus every scope with a cap or an entry.
pub fn scopes(store: &Store) -> Result<Vec<String>, Fail> {
    let q = "SELECT scope FROM ledger_caps UNION SELECT scope FROM ledger_entries";
    let mut v: Vec<String> = store
        .read(|t| t.all::<(String,)>(q, []))
        .map_err(|e| internal(&"ledger", e))?
        .into_iter()
        .map(|(s,)| s)
        .collect();
    v.extend(["art", "ci", "mail", "storage"].map(String::from));
    v.sort();
    v.dedup();
    Ok(v)
}

/// Held (unexpired) and committed micros vs cap for `scope`, current UTC day and month.
pub fn status(store: &Store, ledger: &StoreLedger, scope: &str, now: u64) -> Result<Value, Fail> {
    let mut out = serde_json::Map::new();
    for p in Period::ALL {
        let col = p.as_str(); // "day" | "month": also the column name
        let q = format!(
            "SELECT COALESCE(SUM(CASE WHEN status = 'held' AND expires_ms > ?3
               THEN micros END), 0),
             COALESCE(SUM(CASE WHEN status = 'committed' THEN micros END), 0)
             FROM ledger_entries WHERE scope = ?1 AND {col} = ?2"
        );
        let window = p.key(now);
        let now_i = i64::try_from(now).unwrap_or(i64::MAX);
        let (held, committed) = store
            .read(|t| t.one::<(i64, i64)>(&q, (scope, &window, now_i)))
            .map_err(|e| internal(&"ledger", e))?;
        let cap = ledger.cap(scope, p).map_err(|e| internal(&"ledger", e))?;
        let (held, committed) = (held as u64, committed as u64);
        let left = cap.map(|c| c.saturating_sub(held + committed));
        out.insert(
            col.into(),
            json!({"window": window, "held_micros": held, "committed_micros": committed,
                   "cap_micros": cap, "left_micros": left}),
        );
    }
    out.insert("scope".into(), json!(scope));
    Ok(Value::Object(out))
}
