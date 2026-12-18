//! Refuse secrets in `lilith.toml` or the environment. Values are never echoed.

use super::ConfigError;
use std::ffi::OsString;

/// Where secrets go instead: the vault screen in the admin GUI, after passkey sign-in.
pub const GUI_PATH: &str = "admin > keys > vault";

/// Last name segments that mark a config key as secret-looking.
const WORDS: [&str; 6] = ["token", "secret", "key", "password", "passwd", "apikey"];

/// Env var suffixes that mark a variable as secret-looking.
const ENV_SUFFIXES: [&str; 4] = ["_TOKEN", "_SECRET", "_KEY", "_PASSWORD"];

fn secretish(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let last = lower.rsplit(['_', '-', '.']).next().unwrap_or_default();
    WORDS.contains(&last)
}

fn has_value(v: &toml::Value) -> bool {
    match v {
        toml::Value::String(s) => !s.trim().is_empty(),
        toml::Value::Array(a) => !a.is_empty(),
        toml::Value::Table(t) => !t.is_empty(),
        _ => true,
    }
}

fn walk(table: &toml::Table, prefix: &str, hits: &mut Vec<String>) {
    for (k, v) in table {
        let path = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        if secretish(k) && has_value(v) {
            hits.push(path.clone());
        }
        match v {
            toml::Value::Table(t) => walk(t, &path, hits),
            toml::Value::Array(a) => {
                for (i, item) in a.iter().enumerate() {
                    if let toml::Value::Table(t) = item {
                        walk(t, &format!("{path}[{i}]"), hits);
                    }
                }
            }
            _ => {}
        }
    }
}

fn refuse(what: &str, mut names: Vec<String>) -> Result<(), ConfigError> {
    if names.is_empty() {
        return Ok(());
    }
    names.sort();
    Err(ConfigError::Secret(format!(
        "refusing to start: secret-looking {what} present: {}. Secrets never live in \
         lilith.toml or the environment. Remove them, start lilith, sign in with your \
         passkey and enter each one in the GUI at {GUI_PATH}.",
        names.join(", ")
    )))
}

/// Fail if any key named like a secret carries a value, at any depth.
pub fn check_table(table: &toml::Table) -> Result<(), ConfigError> {
    let mut hits = Vec::new();
    walk(table, "", &mut hits);
    refuse("config key(s)", hits)
}

/// Fail if any `*_TOKEN`, `*_SECRET`, `*_KEY` or `*_PASSWORD` variable is set and non-empty.
pub fn check_env<I>(env: I) -> Result<(), ConfigError>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    let hits = env
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, _)| k.to_string_lossy().to_ascii_uppercase())
        .filter(|k| ENV_SUFFIXES.iter().any(|s| k.ends_with(s)))
        .collect();
    refuse("environment variable(s)", hits)
}
