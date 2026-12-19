//! HEARTH-09: one signed manifest for the whole Hearth install. Assets that name a
//! `part` (tray, lilithd, tunnel) for this system form the bundle; the tray and lilithd
//! must both be there, the tunnel is optional, a part may appear once and no other part
//! name is accepted. Each part is checked and staged like a single installer.

use crate::{Asset, Error, Manifest, Version};

/// Every part name a bundle may carry.
pub const PARTS: &[&str] = &["tray", "lilithd", "tunnel"];
/// Parts a bundle must carry.
pub const REQUIRED: &[&str] = &["tray", "lilithd"];

/// A verified, newer bundle this install may take: one asset per part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    pub version: Version,
    pub parts: Vec<Asset>,
}

impl Bundle {
    pub fn part(&self, name: &str) -> Option<&Asset> {
        self.parts.iter().find(|a| a.part == name)
    }
}

impl Manifest {
    /// The bundle for an install running `current` on `os`/`arch`; the same version rules
    /// as [`Manifest::offer`] (no rollback, `min_from`).
    pub fn bundle(&self, current: &str, os: &str, arch: &str) -> Result<Bundle, Error> {
        let version = self.newer(current)?;
        let mut parts: Vec<Asset> = Vec::new();
        for a in self.assets.iter().filter(|a| !a.part.is_empty()) {
            if !PARTS.contains(&a.part.as_str()) {
                return Err(Error::BadPart(a.part.clone()));
            }
            if !a.fits(os, arch) {
                continue;
            }
            if parts.iter().any(|p| p.part == a.part) {
                return Err(Error::BadPart(a.part.clone()));
            }
            parts.push(a.clone());
        }
        if REQUIRED.iter().any(|r| !parts.iter().any(|p| p.part == *r)) {
            return Err(Error::NoAsset);
        }
        Ok(Bundle { version, parts })
    }
}
