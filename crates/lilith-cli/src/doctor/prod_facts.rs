//! What `doctor prod` reads (REL-17): the instance database on a `mode=ro` connection
//! (newest good backup, last drill, the audit chain), the desktop updater block of
//! tauri.conf.json (public key only) and env var NAMES (values are never read).

use crate::audit::open::uri;
use lilith_kernel::audit::{self, Verdict};
use lilith_kernel::config::Loaded;
use lilith_store::Store;
use std::path::Path;

#[derive(Debug)]
pub struct Facts {
    pub domain: Option<String>,
    /// Age of the newest `ok` backup run; `Ok(None)` = never one.
    pub backup_age_ms: Result<Option<u64>, String>,
    /// Status of the newest restore drill; `Ok(None)` = never one.
    pub drill: Result<Option<String>, String>,
    pub audit: Result<Verdict, String>,
    pub updater: Updater,
    pub secret_env: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Updater {
    NoDesktop,
    Off,
    Keyed,
    Placeholder,
    Unreadable(String),
}

/// Name fragments that mark an env var as holding a secret (names only, never values).
const SECRETISH: [&str; 7] = [
    "SECRET",
    "TOKEN",
    "PASSWORD",
    "PASSWD",
    "PRIVATE",
    "API_KEY",
    "CREDENTIAL",
];

pub fn secret_env(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = names
        .filter(|n| {
            let u = n.to_ascii_uppercase();
            SECRETISH.iter().any(|s| u.contains(s)) || u.ends_with("_KEY")
        })
        .collect();
    out.sort();
    out
}

/// The desktop updater as declared in `<repo>/apps/desktop/src-tauri/tauri.conf.json`.
pub fn updater(repo: &Path) -> Updater {
    let path = repo.join("apps/desktop/src-tauri/tauri.conf.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Updater::NoDesktop;
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return Updater::Unreadable(e.to_string()),
    };
    let u = &v["plugins"]["updater"];
    let key = u["pubkey"].as_str().unwrap_or("").trim();
    match u["active"].as_bool() {
        Some(true) if key.is_empty() || key.to_ascii_uppercase().contains("PLACEHOLDER") => {
            Updater::Placeholder
        }
        Some(true) => Updater::Keyed,
        _ => Updater::Off,
    }
}

fn now_ms() -> u64 {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// One read on the store, or the reason there is no store.
fn q<T>(
    store: &Result<Store, String>,
    f: impl FnOnce(&Store) -> lilith_store::Result<T>,
) -> Result<T, String> {
    store
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|s| f(s).map_err(|e| e.to_string()))
}

pub fn gather(l: &Loaded, repo: &Path, env: impl Iterator<Item = String>) -> Facts {
    let db = l.data.database();
    let store = if db.is_file() {
        Store::open(uri(&db)).map_err(|e| e.to_string())
    } else {
        Err(format!("no database at {}", db.display()))
    };
    let backup_age_ms = q(&store, |s| {
        let (t,): (Option<i64>,) = s.read(|c| {
            c.one(
                "SELECT MAX(finished_at) FROM backups_runs WHERE status = 'ok'",
                [],
            )
        })?;
        Ok(t.map(|t| now_ms().saturating_sub(u64::try_from(t).unwrap_or(0))))
    });
    let drill = q(&store, |s| {
        let r: Option<(String,)> = s.read(|c| {
            c.opt(
                "SELECT status FROM backups_drills ORDER BY finished_at DESC LIMIT 1",
                [],
            )
        })?;
        Ok(r.map(|(s,)| s))
    });
    Facts {
        domain: l.config.domain.clone().filter(|d| !d.trim().is_empty()),
        backup_age_ms,
        drill,
        audit: q(&store, audit::verify),
        updater: updater(repo),
        secret_env: secret_env(env),
    }
}
