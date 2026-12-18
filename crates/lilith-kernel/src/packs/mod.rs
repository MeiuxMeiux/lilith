//! Packs: T2 data-only extensions (card P4-05).
//!
//! A pack is a zip holding `pack.toml`, an optional `pack.sig` and its payload under
//! `files/`. Kinds: skins, section presets, mail and funnel templates, motion presets.
//! Nothing in a pack runs: [`unzip`] refuses traversal, absolute and symlink entries,
//! oversize files and high-ratio (bomb) entries; [`scan`] refuses scripts by content,
//! HTML event handlers, `javascript:` URLs and unsafe SVG. Install is additive (a new
//! directory per content digest, a new `kernel_packs` row); uninstall flips rows back
//! to the previous install and never deletes files or rows.

mod db;
mod install;
mod reject;
mod scan;
mod scan_html;
mod scan_ns;
mod scan_ref;
mod sign;
mod unzip;

#[cfg(test)]
mod tests_life;
#[cfg(test)]
mod tests_reject;
#[cfg(test)]
mod tests_scan;
#[cfg(test)]
mod tests_util;

pub use db::{active, list, migration, Installed, PLUGIN, SCHEMA};
pub use install::{Installer, Uninstalled};
pub use reject::Reject;
pub use sign::{fingerprint, sig_file, Signature};
pub use unzip::{MAX_ARCHIVE, MAX_FILE, MAX_FILES, MAX_RATIO, MAX_TOTAL};

use serde::Deserialize;

/// What a pack carries; skins are validated by the lilith-skin loader at install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Skin,
    Sections,
    Mail,
    Funnel,
    Motion,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Skin => "skin",
            Kind::Sections => "sections",
            Kind::Mail => "mail",
            Kind::Funnel => "funnel",
            Kind::Motion => "motion",
        }
    }
}

/// `pack.toml`. Unknown keys are refused.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    pub kind: Kind,
    pub name: String,
}

impl Manifest {
    /// Parse and check id (`[a-z0-9-]`, 1..=64) and version (`[A-Za-z0-9.+-]`, 1..=32).
    pub fn parse(text: &str) -> Result<Self, Reject> {
        let m: Manifest = toml::from_str(text).map_err(|e| Reject::Manifest(e.to_string()))?;
        let id_ok = (1..=64).contains(&m.id.len())
            && m.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !m.id.starts_with('-');
        let ver_ok = (1..=32).contains(&m.version.len())
            && m.version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
        if !id_ok {
            return Err(Reject::Manifest(format!("bad id {:?}", m.id)));
        }
        if !ver_ok {
            return Err(Reject::Manifest(format!("bad version {:?}", m.version)));
        }
        if m.name.trim().is_empty() || m.name.len() > 120 {
            return Err(Reject::Manifest("name must be 1..=120 bytes".into()));
        }
        Ok(m)
    }
}
