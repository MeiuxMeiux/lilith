//! W8-06: strict decode of an offer price book (instance-owned; a fixture lives at
//! fixtures/nocturne/offer/price-book.toml): unknown keys refused, unique ids,
//! `cents = hours * hourly_cents`, known edition groups.
use crate::error::{codes, PricingError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The status string that counts as keeper-approved.
pub const APPROVED: &str = "approved";
/// The edition group holding Full's pickable add-ons.
pub const ADDON: &str = "addon";

/// One priced row: hours at the house rate, as cents, with its approval status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub hours: i64,
    pub cents: i64,
    pub status: String,
}

impl Row {
    pub fn approved(&self) -> bool {
        self.status == APPROVED
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub status: String,
    pub approved: bool,
    pub currency: String,
    pub as_of: String,
    pub card: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rates {
    pub status: String,
    pub hourly_cents: i64,
    pub house_factor_bp: u32,
    pub specialist_factor_bp: u32,
    pub preset_discount_bp: u32,
    pub custom_work_discount_bp: u32,
    pub hosting_tier: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edition {
    pub id: String,
    pub name: String,
    pub profile: String,
    pub includes: Vec<String>,
    pub base: Row,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub id: String,
    pub name: String,
    pub edition: String,
    pub ready: bool,
    pub evidence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<String>,
    /// A PAID pass-through cost billed at cost, never folded into the package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passthrough: Option<String>,
    pub build: Row,
    pub lilith: Row,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    pub status: String,
    pub public_name: String,
    pub one_line: String,
    pub custom_label: String,
    pub building_label: String,
    pub edition: BTreeMap<String, String>,
}

/// The whole offer book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub meta: Meta,
    pub rates: Rates,
    pub edition: Vec<Edition>,
    pub module: Vec<Module>,
    pub copy: Copy,
}

impl Offer {
    /// Decode TOML and validate. Every failure carries a stable `pricing.*` code.
    pub fn from_toml(text: &str) -> Result<Offer> {
        let o: Offer =
            toml::from_str(text).map_err(|e| PricingError::new(codes::DECODE, e.to_string()))?;
        o.validate()?;
        Ok(o)
    }

    pub fn edition(&self, id: &str) -> Option<&Edition> {
        self.edition.iter().find(|e| e.id == id)
    }
}
