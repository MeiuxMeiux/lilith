//! Demo mode (the Maya persona feeds `just shots`) can never be on in production.
//! Production = a `.lilith-production` marker in the repo or its data dir, or
//! LILITH_ENV=production. Demo settings live in `ops/demo.toml`.

use crate::doctor::Check;
use std::path::Path;

pub fn enabled(repo: &Path) -> Option<bool> {
    let t: toml::Table = std::fs::read_to_string(repo.join("ops/demo.toml"))
        .ok()?
        .parse()
        .ok()?;
    t.get("enabled")?.as_bool()
}

fn data_dir(repo: &Path) -> String {
    let t: Option<toml::Table> = std::fs::read_to_string(repo.join("lilith.toml"))
        .ok()
        .and_then(|s| s.parse().ok());
    t.and_then(|t| Some(t.get("paths")?.get("data")?.as_str()?.to_string()))
        .unwrap_or_else(|| "data".into())
}

pub fn production(repo: &Path) -> Option<String> {
    if std::env::var("LILITH_ENV").is_ok_and(|v| v == "production") {
        return Some("LILITH_ENV=production".into());
    }
    [repo.to_path_buf(), repo.join(data_dir(repo))]
        .iter()
        .map(|d| d.join(".lilith-production"))
        .find(|m| m.exists())
        .map(|m| m.display().to_string())
}

pub fn check(repo: &Path) -> Check {
    match (enabled(repo), production(repo)) {
        (Some(true), Some(why)) => Check::fail(
            "demo",
            format!("demo mode is on in production ({why})"),
            "set enabled = false in ops/demo.toml; demo data is for shots only",
        ),
        (Some(true), None) => Check::warn(
            "demo",
            "demo mode is on (not production)",
            "turn it off after `just shots`",
        ),
        (Some(false), _) => Check::pass("demo", "demo mode off"),
        (None, _) => Check::pass("demo", "no ops/demo.toml"),
    }
}
