//! `lilith doctor bundle` (card W6-03a): one NEW tar of diagnostics with no secrets:
//! doctor.json, versions.json, config.json (allowlisted keys only, the rest
//! "[redacted]"), the last lines of each `<data>/logs/*.log` through [`redact`], and
//! schema.json (table names + row counts, no rows). Vault files, key folders and the
//! database file are never included: [`Files`] gates every open (allowlist + denylist).

#[path = "bundle_tar.rs"]
mod tar;
#[cfg(test)]
#[path = "bundle_tests.rs"]
mod tests;

use super::bundle_files::Gate;
use super::{probe::Probe, redact, selftest_db as db, Check, Ctx};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const LOG_LINES: usize = 200;

/// Config keys copied as values (still redacted); every other key becomes "[redacted]".
const SAFE: &[&str] = &[
    "name",
    "slug",
    "domain",
    "data_dir",
    "plugins",
    "skin",
    "targets",
    "storage.backend",
    "storage.region",
    "budgets.art_usd",
    "budgets.mail_usd",
    "budgets.ci_usd",
    "budgets.bucket_usd",
];

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(&redact::value(v)).unwrap_or_default()
}

/// The allowlisted view of a lilith.toml text.
pub fn config(text: &str) -> Value {
    let Ok(t) = text.parse::<toml::Table>() else {
        return json!({"unparsed": redact::MARK});
    };
    fn walk(t: &toml::Table, prefix: &str) -> Map<String, Value> {
        let mut out = Map::new();
        for (k, v) in t {
            let path = format!("{prefix}{k}");
            let val = match v {
                toml::Value::Table(sub) => Value::Object(walk(sub, &format!("{path}."))),
                _ if SAFE.contains(&path.as_str()) => {
                    redact::value(&serde_json::to_value(v).unwrap_or(Value::Null))
                }
                _ => json!(redact::MARK),
            };
            out.insert(k.clone(), val);
        }
        out
    }
    Value::Object(walk(&t, ""))
}

/// `data_dir` from a raw config text (default `data`), beside the config file.
pub fn data_dir(text: &str, cfg: &Path) -> Option<PathBuf> {
    let t: toml::Table = text.parse().ok()?;
    let d = t.get("data_dir").map_or(Some("data"), |v| v.as_str())?;
    Some(cfg.parent()?.join(d))
}

fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut s = lines[lines.len().saturating_sub(n)..].join("\n");
    s.push('\n');
    redact::text(&s)
}

fn schema(data: &Path) -> Value {
    let path = lilith_kernel::config::DataDir::new(data).database();
    let s = match db::open_ro(&path) {
        Ok(s) => s,
        Err(e) => return json!({"error": redact::text(&e)}),
    };
    let tables = db::tables(&s).map(|v| {
        v.into_iter()
            .map(|(n, c)| json!({"name": n, "rows": c}))
            .collect::<Vec<_>>()
    });
    json!({
        "tables": tables.unwrap_or_default(),
        "migrations": db::migrations(&s).ok().flatten().unwrap_or_default(),
    })
}

/// Every member (name, bytes), built from probes and gated reads only.
pub fn members(p: &dyn Probe, f: &Gate<'_>, ctx: &Ctx, checks: &[Check]) -> Vec<(String, Vec<u8>)> {
    let env = super::result(checks).unwrap_or_else(|e| e.data.unwrap_or_default());
    let versions = json!({
        "lilith": env!("CARGO_PKG_VERSION"),
        "plugin_api": lilith_kernel::PLUGIN_API,
        "os": p.os(),
        "arch": std::env::consts::ARCH,
        "rustc": p.run("rustc", &["--version"]),
    });
    let cfg_v = f
        .read(&f.config)
        .map_or(json!({"absent": true}), |t| config(&t));
    let mut out = vec![
        ("doctor.json".to_string(), pretty(&env)),
        ("versions.json".to_string(), pretty(&versions)),
        ("config.json".to_string(), pretty(&cfg_v)),
    ];
    if let Some(data) = &ctx.data_dir {
        for log in f.logs() {
            let (Some(name), Some(text)) = (log.file_name(), f.read(&log)) else {
                continue;
            };
            let name = redact::line(&name.to_string_lossy());
            out.push((format!("logs/{name}"), tail(&text, LOG_LINES)));
        }
        out.push(("schema.json".to_string(), pretty(&schema(data))));
    }
    out.into_iter().map(|(n, s)| (n, s.into_bytes())).collect()
}

/// A NEW archive path in `dir`: `lilith-doctor-<secs>[-n].tar`, never an existing file.
pub fn write(dir: &Path, secs: u64, members: &[(String, Vec<u8>)]) -> std::io::Result<PathBuf> {
    let bytes = tar::build(members, secs);
    for n in 0..100 {
        let name = match n {
            0 => format!("lilith-doctor-{secs}.tar"),
            _ => format!("lilith-doctor-{secs}-{n}.tar"),
        };
        let path = dir.join(name);
        match tar::write_new(&path, &bytes) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("100 bundle names already taken here"))
}
