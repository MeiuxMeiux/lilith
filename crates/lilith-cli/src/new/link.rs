//! How a generated product links the lilith libraries (REL-14): a `path` to a checkout
//! (the default while lilith is unpublished) or a `git` URL pinned to a tag. Git mode writes
//! no local path into any manifest, so the product builds on any box that can fetch the tag.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    /// An absolute lilith checkout (relative in manifests when it shares a parent tree).
    Path(PathBuf),
    /// `git = url, tag = tag` on every lilith dependency.
    Git { url: String, tag: String },
}

impl Link {
    /// The checkout, in path mode only (git mode has no local tree to read).
    pub fn checkout(&self) -> Option<&Path> {
        match self {
            Link::Path(p) => Some(p),
            Link::Git { .. } => None,
        }
    }

    /// The source part of one dependency line for the crate at `dir` (under the checkout),
    /// as the manifest in `crate_dir` (absolute) should see it.
    pub fn source(&self, crate_dir: &Path, dir: &str) -> String {
        let q = |s: String| toml::Value::String(s).to_string();
        match self {
            Link::Path(p) => {
                let root = super::libs::relative(crate_dir, p).unwrap_or_else(|| p.clone());
                let root = root.to_string_lossy().replace('\\', "/");
                format!("path = {}", q(format!("{root}/{dir}")))
            }
            Link::Git { url, tag } => format!("git = {}, tag = {}", q(url.clone()), q(tag.clone())),
        }
    }
}

/// `--lilith-path` / `--lilith-git` + `--lilith-tag` (flag, value) pairs to one link.
/// Err is a usage message (exit 2).
pub fn resolve(flags: Vec<(String, String)>) -> Result<Link, String> {
    let get = |k: &str| {
        let v: Vec<&String> = flags.iter().filter(|f| f.0 == k).map(|f| &f.1).collect();
        match v.len() {
            0 => Ok(None),
            1 => Ok(Some(v[0].clone())),
            _ => Err(format!("{k} given twice")),
        }
    };
    match (
        get("--lilith-path")?,
        get("--lilith-git")?,
        get("--lilith-tag")?,
    ) {
        (p, None, None) => super::libs::checkout(p.map(PathBuf::from)).map(Link::Path),
        (None, Some(url), Some(tag)) => Ok(Link::Git {
            url: git_url(url)?,
            tag: git_tag(tag)?,
        }),
        (Some(_), _, _) => Err("--lilith-path or --lilith-git, not both".into()),
        _ => Err("--lilith-git and --lilith-tag go together".into()),
    }
}

fn git_url(u: String) -> Result<String, String> {
    let scheme = ["https://", "ssh://", "file://"]
        .iter()
        .any(|s| u.starts_with(s));
    let clean = !u
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "\"'\\".contains(c));
    match scheme && clean && u.len() <= 300 {
        true => Ok(u),
        false => Err(format!(
            "bad --lilith-git {u:?}: an https://, ssh:// or file:// URL"
        )),
    }
}

fn git_tag(t: String) -> Result<String, String> {
    let ok = t.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && t.len() <= 100
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c));
    match ok {
        true => Ok(t),
        false => Err(format!(
            "bad --lilith-tag {t:?}: use [A-Za-z0-9][A-Za-z0-9._+-]*"
        )),
    }
}
