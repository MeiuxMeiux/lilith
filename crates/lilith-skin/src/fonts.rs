//! Font catalog: the families vendored in ui/kit/fonts/fonts.toml.
use crate::SkinError;
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path};

#[derive(Debug, Clone, Default)]
pub struct FontCatalog(BTreeSet<String>);

#[derive(Deserialize)]
struct Doc {
    #[serde(default)]
    font: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    family: String,
}

impl FontCatalog {
    pub fn from_toml(text: &str) -> Result<Self, SkinError> {
        let doc: Doc = toml::from_str(text).map_err(|e| SkinError::BadManifest(e.to_string()))?;
        Ok(Self(doc.font.into_iter().map(|f| f.family).collect()))
    }
    pub fn load(path: &Path) -> Result<Self, SkinError> {
        let t = std::fs::read_to_string(path).map_err(|e| SkinError::Io(e.to_string()))?;
        Self::from_toml(&t)
    }
    pub fn contains(&self, family: &str) -> bool {
        self.0.contains(family)
    }
}
