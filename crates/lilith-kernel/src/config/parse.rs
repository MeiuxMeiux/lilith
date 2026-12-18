//! Turn a TOML table into a typed [`Config`]. Unknown keys warn; bad types fail clearly.

use super::budgets::budgets;
pub use super::budgets::Budgets;
use super::ConfigError;
use std::path::PathBuf;
use toml::{Table, Value};

// `csp` (script_src / connect_src lists) is read by the host binary into `http::SiteSrc`.
const TOP: [&str; 12] = [
    "name",
    "title",
    "slug",
    "domain",
    "data_dir",
    "plugins",
    "skin",
    "targets",
    "storage",
    "budgets",
    "trusted_proxies",
    "csp",
];
const STORAGE: [&str; 3] = ["backend", "endpoint", "region"];

/// The product config: names, paths, targets, storage shape and budgets. No secrets.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub name: String,
    /// Human title for public pages (DOGFOOD-02); `None` when unset or blank.
    pub title: Option<String>,
    pub slug: String,
    pub domain: Option<String>,
    pub data_dir: PathBuf,
    pub plugins: Vec<String>,
    pub skin: String,
    pub targets: Vec<String>,
    pub storage: Storage,
    pub budgets: Budgets,
    /// Reverse proxies whose `X-Forwarded-For` the limiters believe (`ip` or `ip/prefix`,
    /// checked by `limits::Proxies::parse`). Empty (default) = the TCP peer is the client.
    pub trusted_proxies: Vec<String>,
}

impl Config {
    /// The public display name: `title` when set, else `name`.
    pub fn display_name(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }
}

/// Storage backend shape; credentials live in the vault, never here.
#[derive(Debug, Clone, PartialEq)]
pub struct Storage {
    pub backend: String,
    pub endpoint: Option<String>,
    pub region: Option<String>,
}

pub(super) fn bad(key: &str, want: &str) -> ConfigError {
    ConfigError::Invalid(format!("lilith.toml: `{key}` must be {want}"))
}

pub(super) fn warn_unknown(t: &Table, prefix: &str, known: &[&str], warnings: &mut Vec<String>) {
    for k in t.keys().filter(|k| !known.contains(&k.as_str())) {
        warnings.push(format!("lilith.toml: unknown key `{prefix}{k}` ignored"));
    }
}

fn opt_str(t: &Table, k: &str, path: &str) -> Result<Option<String>, ConfigError> {
    match t.get(k) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(bad(path, "a string")),
    }
}

fn str_list(t: &Table, k: &str) -> Result<Vec<String>, ConfigError> {
    let Some(v) = t.get(k) else {
        return Ok(Vec::new());
    };
    let items = v.as_array().ok_or_else(|| bad(k, "a list of strings"))?;
    items
        .iter()
        .map(|i| {
            i.as_str()
                .map(str::to_string)
                .ok_or_else(|| bad(k, "a list of strings"))
        })
        .collect()
}

fn sub<'a>(t: &'a Table, k: &str) -> Result<Option<&'a Table>, ConfigError> {
    t.get(k)
        .map(|v| v.as_table().ok_or_else(|| bad(k, "a table")))
        .transpose()
}

fn storage(t: Option<&Table>, warnings: &mut Vec<String>) -> Result<Storage, ConfigError> {
    let empty = Table::new();
    let t = t.unwrap_or(&empty);
    warn_unknown(t, "storage.", &STORAGE, warnings);
    let backend = opt_str(t, "backend", "storage.backend")?.unwrap_or_else(|| "local".into());
    if !["local", "s3"].contains(&backend.as_str()) {
        return Err(bad("storage.backend", "\"local\" or \"s3\""));
    }
    let endpoint = opt_str(t, "endpoint", "storage.endpoint")?;
    Ok(Storage {
        backend,
        endpoint,
        region: opt_str(t, "region", "storage.region")?,
    })
}

/// Build a [`Config`] from a parsed table, pushing unknown-key warnings.
pub fn config(t: &Table, warnings: &mut Vec<String>) -> Result<Config, ConfigError> {
    warn_unknown(t, "", &TOP, warnings);
    let name = opt_str(t, "name", "name")?.filter(|n| !n.trim().is_empty());
    let name = name.ok_or_else(|| bad("name", "a non-empty string"))?;
    let slug = match opt_str(t, "slug", "slug")? {
        Some(s) => s,
        None => name.trim().to_ascii_lowercase().replace([' ', '_'], "-"),
    };
    crate::bucket_name(&slug, "media").map_err(|_| bad("slug", "lowercase a-z, 0-9 and -"))?;
    let data_dir = opt_str(t, "data_dir", "data_dir")?.unwrap_or_else(|| "data".into());
    if data_dir.trim().is_empty() {
        return Err(bad("data_dir", "a non-empty path"));
    }
    Ok(Config {
        name,
        title: opt_str(t, "title", "title")?.filter(|s| !s.trim().is_empty()),
        slug,
        domain: opt_str(t, "domain", "domain")?,
        data_dir: PathBuf::from(data_dir),
        plugins: str_list(t, "plugins")?,
        skin: opt_str(t, "skin", "skin")?.unwrap_or_else(|| "vesper".into()),
        targets: str_list(t, "targets")?,
        storage: storage(sub(t, "storage")?, warnings)?,
        budgets: budgets(sub(t, "budgets")?, warnings)?,
        trusted_proxies: str_list(t, "trusted_proxies")?,
    })
}
