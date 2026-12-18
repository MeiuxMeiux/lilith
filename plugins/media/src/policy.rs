//! Item metadata and its rules. The portrait rule is code, not convention: an item
//! marked `generated` can never also be marked `has_person` (and the table refuses it).

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// How we came to hold an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    /// The owner handed it over.
    OwnerSupplied,
    /// The owner approved its use.
    OwnerOk,
    /// Made by the site's own team.
    Ours,
    /// Machine generated.
    Generated,
}

impl Consent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OwnerSupplied => "owner_supplied",
            Self::OwnerOk => "owner_ok",
            Self::Ours => "ours",
            Self::Generated => "generated",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "owner_supplied" => Self::OwnerSupplied,
            "owner_ok" => Self::OwnerOk,
            "ours" => Self::Ours,
            "generated" => Self::Generated,
            _ => return None,
        })
    }
}

/// Editable metadata of one item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub alt: String,
    #[serde(default)]
    pub credit: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub source_url: String,
    pub consent: Consent,
    #[serde(default)]
    pub has_person: bool,
    #[serde(default = "half")]
    pub focal_x: f64,
    #[serde(default = "half")]
    pub focal_y: f64,
}

fn half() -> f64 {
    0.5
}

const TEXT_MAX: usize = 1000;

impl Meta {
    /// Metadata with only a consent set (focal point centred).
    pub fn new(consent: Consent) -> Self {
        Self {
            alt: String::new(),
            credit: String::new(),
            licence: String::new(),
            source_url: String::new(),
            consent,
            has_person: false,
            focal_x: 0.5,
            focal_y: 0.5,
        }
    }

    /// Check every rule; the first broken one is the error.
    pub fn check(&self) -> Result<()> {
        if self.consent == Consent::Generated && self.has_person {
            return Err(Error::Refused("a generated item may not show a person"));
        }
        let texts = [&self.alt, &self.credit, &self.licence, &self.source_url];
        if texts.iter().any(|t| t.len() > TEXT_MAX) {
            return Err(Error::Refused("text field too long"));
        }
        let url = &self.source_url;
        if !url.is_empty() && !url.starts_with("https://") {
            return Err(Error::Refused("source_url must be https"));
        }
        let unit = |v: f64| (0.0..=1.0).contains(&v);
        if !unit(self.focal_x) || !unit(self.focal_y) {
            return Err(Error::Refused("focal point outside 0..1"));
        }
        Ok(())
    }
}
