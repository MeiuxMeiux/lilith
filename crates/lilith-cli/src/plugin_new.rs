//! `lilith plugin new <id> [dir]` (card P4-07): renders templates/plugin/ (embedded at
//! build time) into a NEW directory, `plugins/<id>` by default. Refuses an invalid id
//! and an existing target; never overwrites a file. Output and exit codes: contract::cmds.
//! Std plus `lilith_sdk::Manifest` only: lilith-sdk's tests include this file to check
//! the scaffold, and the id rule (with the core reserved prefixes) is the sdk's own.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

macro_rules! tmpl {
    ($p:literal) => {
        include_str!(concat!("../../../templates/plugin/", $p, ".tmpl"))
    };
}

/// Output path (relative to the plugin dir) and template text.
pub const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", tmpl!("Cargo.toml")),
    ("plugin.toml", tmpl!("plugin.toml")),
    (
        "migrations/0001_init.sql",
        tmpl!("migrations/0001_init.sql"),
    ),
    ("src/lib.rs", tmpl!("src/lib.rs")),
    ("tests/contract.rs", tmpl!("tests/contract.rs")),
];

// Golden output (tests/golden/plugin_new_usage.json) pins this text; a reserved core
// prefix (`kernel`, `audit-x`, ...) is refused under the same message.
const RULE: &str = "use [a-z][a-z0-9-]*, at most 48 bytes, no trailing or doubled '-'";

#[derive(Debug)]
pub enum Error {
    BadId(String),
    Exists(PathBuf),
    Io(PathBuf, io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadId(id) => write!(f, "bad plugin id {id:?}: {RULE}"),
            Error::Exists(p) => write!(f, "{} exists; refusing to overwrite", p.display()),
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
        }
    }
}

/// The sdk manifest's rule ([`RULE`]), reserved core prefixes included (BETA-PL-05).
pub fn valid_id(id: &str) -> bool {
    lilith_sdk::Manifest::valid_id(id)
}

fn words(id: &str, sep: &str) -> String {
    let cap = |w: &str| {
        let mut c = w.chars();
        c.next()
            .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
            .unwrap_or_default()
    };
    id.split('-').map(cap).collect::<Vec<_>>().join(sep)
}

/// Every file of the scaffold for `id`, rendered in memory.
pub fn render(id: &str) -> Result<Vec<(&'static str, String)>, Error> {
    if !valid_id(id) {
        return Err(Error::BadId(id.into()));
    }
    let snake = id.replace('-', "_");
    let vars = [
        ("{{id}}", id.to_string()),
        ("{{name}}", words(id, " ")),
        ("{{type}}", words(id, "")),
        ("{{crate}}", snake.clone()),
        ("{{prefix}}", format!("{snake}_")),
    ];
    let fill = |t: &str| vars.iter().fold(t.to_string(), |s, (k, v)| s.replace(k, v));
    Ok(FILES.iter().map(|(p, t)| (*p, fill(t))).collect())
}

/// Render `id` into the new directory `dir`. Nothing is written if `dir` exists.
pub fn scaffold(id: &str, dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let files = render(id)?;
    let io = |p: &Path| {
        let p = p.to_path_buf();
        move |e| Error::Io(p, e)
    };
    if dir.symlink_metadata().is_ok() {
        return Err(Error::Exists(dir.into()));
    }
    if let Some(parent) = dir.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(io(parent))?;
    }
    fs::create_dir(dir).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => Error::Exists(dir.into()),
        _ => Error::Io(dir.into(), e),
    })?;
    let mut out = Vec::new();
    for (rel, text) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(io(parent))?;
        }
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(io(&path))?;
        f.write_all(text.as_bytes()).map_err(io(&path))?;
        out.push(path);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{render, valid_id, Error};

    #[test]
    fn reserved_core_prefixes_are_refused_like_the_sdk() {
        for id in [
            "kernel",
            "audit-trail",
            "vault",
            "users",
            "session-x",
            "webauthn",
        ] {
            assert!(!valid_id(id), "{id}");
            assert!(matches!(render(id), Err(Error::BadId(_))), "{id}");
        }
        for id in ["nocturne-notes", "auditor", "vaults-x"] {
            assert!(valid_id(id), "{id}");
        }
    }
}
