//! What a release is, validated before anything touches the store: a channel from
//! [`CHANNELS`], a version `lilith_update` can order, short notes, and one artifact per
//! `(os, arch)` with a plain file name, a size and a lowercase sha256.

use serde::Serialize;

use crate::{Error, Result};

/// The only channels (anything else is refused, never a path).
pub const CHANNELS: &[&str] = &["beta", "stable"];
/// Systems a download may name.
pub const OSES: &[&str] = &["linux", "windows", "macos"];
/// Longest release notes kept (characters).
pub const MAX_NOTES: usize = 4000;
/// Most artifacts in one release.
pub const MAX_ARTIFACTS: usize = 16;
/// Largest artifact a release may list, and the one limit `/dl` serves (bytes, R3).
pub const MAX_SIZE: u64 = 2 * 1024 * 1024 * 1024;

/// One download in a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Artifact {
    pub os: String,
    pub arch: String,
    pub file_name: String,
    pub size: u64,
    pub sha256: String,
}

/// A release to publish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRelease {
    pub channel: String,
    pub version: String,
    pub notes: String,
    pub artifacts: Vec<Artifact>,
}

/// A stored release (a row of `releases_manifests` plus its artifacts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Release {
    pub id: i64,
    pub channel: String,
    pub version: String,
    pub notes: String,
    pub created_at: i64,
    pub artifacts: Vec<Artifact>,
}

/// True for 64 lowercase hex characters.
pub fn is_sha(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn word(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

impl Artifact {
    fn check(&self) -> Result<()> {
        if !OSES.contains(&self.os.as_str()) {
            return Err(Error::Bad("os"));
        }
        if !word(&self.arch, 16) {
            return Err(Error::Bad("arch"));
        }
        if !word(&self.file_name, 128) {
            return Err(Error::Bad("file_name"));
        }
        if self.size == 0 || self.size > MAX_SIZE {
            return Err(Error::Bad("size"));
        }
        if !is_sha(&self.sha256) {
            return Err(Error::Bad("sha256"));
        }
        Ok(())
    }
}

impl NewRelease {
    /// Refuses anything outside the shape above; duplicates by `(os, arch)` too.
    pub fn check(&self) -> Result<()> {
        if !CHANNELS.contains(&self.channel.as_str()) {
            return Err(Error::Bad("channel"));
        }
        if self.version.len() > 64 || lilith_update::Version::parse(&self.version).is_err() {
            return Err(Error::Bad("version"));
        }
        if self.notes.chars().count() > MAX_NOTES {
            return Err(Error::Bad("notes"));
        }
        if self.artifacts.is_empty() || self.artifacts.len() > MAX_ARTIFACTS {
            return Err(Error::Bad("artifacts"));
        }
        let mut seen = std::collections::HashSet::new();
        for a in &self.artifacts {
            a.check()?;
            if !seen.insert((a.os.as_str(), a.arch.as_str())) {
                return Err(Error::Bad("duplicate target"));
            }
        }
        Ok(())
    }
}
