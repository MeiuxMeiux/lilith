//! skin.toml: data only, unknown keys rejected, fonts checked against the catalog.
use crate::{FontCatalog, Layout, SkinError};
use serde::{Deserialize, Serialize};

/// Skin id byte cap; the same cap as a plugin id (Q13-02c).
const MAX_ID: usize = 48;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Fonts {
    pub display: String,
    pub body: String,
    pub mono: String,
}

/// A pack-shipped font (`[[font]]`): an OFL woff2 under `assets/`, checked by the pack loader.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FontFile {
    pub family: String,
    pub file: String,
    pub license: String,
}

/// `[art]`: optional admin artwork slots, each `assets/<name>.{png,jpg,webp}` (DD-42).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub header: Option<String>,
    pub hero: Option<String>,
    pub empty: Option<String>,
    pub welcome: Option<String>,
}

impl Art {
    /// (slot, file) for every slot that names a file.
    pub fn slots(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let all = [
            ("header", &self.header),
            ("hero", &self.hero),
            ("empty", &self.empty),
            ("welcome", &self.welcome),
        ];
        all.into_iter()
            .filter_map(|(k, v)| Some((k, v.as_deref()?)))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub id: String,
    pub default_variant: String,
    pub motion: String,
    pub background: String,
    pub fonts: Fonts,
    #[serde(default, skip_serializing_if = "Layout::is_default")]
    pub layout: Layout,
    #[serde(default, rename = "font", skip_serializing_if = "Vec::is_empty")]
    pub font_files: Vec<FontFile>,
    /// `admin = true`: a product pack the admin page wears by default (a user's own pick
    /// still wins); the public site keeps the Appearance default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub admin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<Art>,
}

impl Manifest {
    pub fn parse(text: &str, fonts: &FontCatalog) -> Result<Self, SkinError> {
        let m: Manifest =
            toml::from_str(text).map_err(|e| SkinError::BadManifest(e.to_string()))?;
        let id_ok = (1..=MAX_ID).contains(&m.id.len())
            && m.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !id_ok {
            return Err(SkinError::BadManifest(format!(
                "id '{}' must be [a-z0-9-]+, at most {MAX_ID} bytes",
                m.id
            )));
        }
        if !matches!(m.default_variant.as_str(), "dark" | "light") {
            return Err(SkinError::BadManifest(
                "default_variant must be dark|light".into(),
            ));
        }
        if !matches!(m.motion.as_str(), "none" | "subtle" | "lively") {
            return Err(SkinError::BadManifest(
                "motion must be none|subtle|lively".into(),
            ));
        }
        let f = &m.fonts;
        for (field, f) in [
            ("display", &f.display),
            ("body", &f.body),
            ("mono", &f.mono),
        ] {
            if f.trim().is_empty() {
                return Err(SkinError::BadManifest(format!(
                    "fonts.{field} must not be empty"
                )));
            }
            if !fonts.contains(f) && !m.font_files.iter().any(|x| &x.family == f) {
                return Err(SkinError::UnknownFont(f.clone()));
            }
        }
        Ok(m)
    }
}
