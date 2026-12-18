//! `lilith.toml` loader and data-dir layout (card K1-01).
//!
//! The config holds names, paths, targets and budgets, never secrets. A secret-looking
//! config value or environment variable refuses the start and points at the GUI vault.
//! Unknown keys come back as warnings, never errors. This module is the only place in
//! the workspace that reads the process environment (`scripts/check.sh` allowlists it).

mod budgets;
mod layout;
mod manifest;
mod parse;
mod secrets;
#[cfg(test)]
mod tests;

use std::{ffi::OsString, fmt, fs, io, path::Path, path::PathBuf};

pub use layout::{DataDir, SUBDIRS};
pub use parse::{Budgets, Config, Storage};
pub use secrets::GUI_PATH;

/// Why the config could not be loaded. Messages never contain a secret value.
#[derive(Debug)]
pub enum ConfigError {
    /// The file could not be read.
    Io(PathBuf, io::Error),
    /// The file is not valid TOML.
    Toml(String),
    /// A secret-looking key or env var is present; the message names the GUI path.
    Secret(String),
    /// A known key has the wrong type or an unusable value.
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(p, e) => write!(f, "cannot read {}: {e}", p.display()),
            Self::Toml(e) => write!(f, "lilith.toml is not valid TOML: {e}"),
            Self::Secret(m) | Self::Invalid(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ConfigError {}

/// A parsed config, its data directory, and any warnings (unknown keys) to print.
#[derive(Debug)]
pub struct Loaded {
    pub config: Config,
    pub data: DataDir,
    pub warnings: Vec<String>,
}

/// Load `path`, checking the real process environment for secrets first.
pub fn load(path: &Path) -> Result<Loaded, ConfigError> {
    load_with_env(path, std::env::vars_os())
}

/// Load `path`, checking the given environment instead of the process one (tests).
pub fn load_with_env<I>(path: &Path, env: I) -> Result<Loaded, ConfigError>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    secrets::check_env(env)?;
    let text = fs::read_to_string(path).map_err(|e| ConfigError::Io(path.to_path_buf(), e))?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    from_str(&text, base)
}

/// Parse config text; a relative `data_dir` resolves against `base`.
pub fn from_str(text: &str, base: &Path) -> Result<Loaded, ConfigError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| ConfigError::Toml(e.message().to_string()))?;
    secrets::check_table(&table)?;
    let table = manifest::flatten(table);
    let mut warnings = Vec::new();
    let config = parse::config(&table, &mut warnings)?;
    let data = DataDir::new(base.join(&config.data_dir));
    Ok(Loaded {
        config,
        data,
        warnings,
    })
}
