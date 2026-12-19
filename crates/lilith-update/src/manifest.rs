use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Version};

/// One download for one system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub os: String,
    pub arch: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    /// HEARTH-09 bundle part (`tray`, `lilithd`, `tunnel`); empty = the one installer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part: String,
}

impl Asset {
    /// For `os`/`arch`, an https URL, a 64-hex sha256 and a non-zero size.
    pub(crate) fn fits(&self, os: &str, arch: &str) -> bool {
        self.os == os
            && self.arch == arch
            && self.url.starts_with("https://")
            && self.sha256.len() == 64
            && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && self.size > 0
    }

    /// Refuses bytes whose size or sha256 differ from the manifest's.
    pub fn check(&self, bytes: &[u8]) -> Result<(), Error> {
        let sum: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if bytes.len() as u64 == self.size && sum.eq_ignore_ascii_case(&self.sha256) {
            Ok(())
        } else {
            Err(Error::Mismatch)
        }
    }

    /// The last path segment of the URL, if it is a plain file name.
    pub fn file_name(&self) -> Option<&str> {
        let name = self.url.rsplit('/').next()?;
        let ok = !name.is_empty() && name != ".." && !name.starts_with('.');
        ok.then_some(name).filter(|n| {
            n.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    }
}

/// What a channel offers right now. Times are unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub channel: String,
    pub version: String,
    pub released: i64,
    pub expires: i64,
    /// Oldest running version that may update in place; older installs update by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_from: Option<String>,
    /// Share of installs offered this release, 0..=100. A missing field means 100.
    #[serde(default = "full")]
    pub rollout: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub assets: Vec<Asset>,
}

fn full() -> u8 {
    100
}

/// A verified, newer release this install may take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    pub asset: Asset,
}

impl Manifest {
    /// The offer for an install running `current` on `os`/`arch`. Refuses a version that
    /// is not strictly newer (no rollback, no reinstall) and a `current` below `min_from`.
    pub fn offer(&self, current: &str, os: &str, arch: &str) -> Result<Offer, Error> {
        Ok(Offer {
            version: self.newer(current)?,
            asset: self.asset(os, arch)?.clone(),
        })
    }

    /// The offered version if strictly newer than `current` and `current` >= `min_from`.
    pub(crate) fn newer(&self, current: &str) -> Result<Version, Error> {
        let offered = Version::parse(&self.version)?;
        let running = Version::parse(current)?;
        if offered <= running {
            return Err(Error::NotNewer);
        }
        if let Some(min) = &self.min_from {
            if running < Version::parse(min)? {
                return Err(Error::BelowMinFrom(min.clone()));
            }
        }
        Ok(offered)
    }

    /// The well-formed single installer (no `part`) for one system.
    pub fn asset(&self, os: &str, arch: &str) -> Result<&Asset, Error> {
        self.assets
            .iter()
            .find(|a| a.part.is_empty() && a.fits(os, arch))
            .ok_or(Error::NoAsset)
    }
}
