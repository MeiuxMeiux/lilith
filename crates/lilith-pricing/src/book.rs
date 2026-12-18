//! Strict price book decode: unknown keys, wrong types, negative prices, unknown
//! references and bad versions are all typed errors.
use crate::error::{codes, PricingError, Result};
use crate::round::BPS_ONE;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The only price book version this crate accepts.
pub const BOOK_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub sku: String,
    pub name: String,
    pub unit_cents: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_qty: Option<u32>,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnobOption {
    pub id: String,
    pub delta_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Combo {
    pub id: String,
    pub skus: Vec<String>,
    pub off_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceBook {
    pub version: u32,
    pub items: Vec<Item>,
    #[serde(default)]
    pub knobs: BTreeMap<String, Vec<KnobOption>>,
    #[serde(default)]
    pub combos: Vec<Combo>,
}

fn err(code: &'static str, detail: String) -> PricingError {
    PricingError::new(code, detail)
}

impl PriceBook {
    /// Decode and validate. Every failure carries a stable `pricing.*` code.
    pub fn from_json(text: &str) -> Result<PriceBook> {
        let book: PriceBook =
            serde_json::from_str(text).map_err(|e| err(codes::DECODE, e.to_string()))?;
        book.validate()?;
        Ok(book)
    }

    /// Structural checks beyond the serde shape.
    pub fn validate(&self) -> Result<()> {
        if self.version != BOOK_VERSION {
            return Err(err(
                codes::VERSION,
                format!("version {} (want {BOOK_VERSION})", self.version),
            ));
        }
        let mut skus = BTreeSet::new();
        for it in &self.items {
            if it.sku.is_empty() || !skus.insert(it.sku.as_str()) {
                return Err(err(codes::DUPLICATE, format!("sku {:?}", it.sku)));
            }
            if it.unit_cents < 0 {
                return Err(err(codes::NEGATIVE, format!("unit_cents of {}", it.sku)));
            }
            if it.min_qty == Some(0) {
                return Err(err(codes::QTY, format!("min_qty 0 on {}", it.sku)));
            }
        }
        for (sku, opts) in &self.knobs {
            if !skus.contains(sku.as_str()) {
                return Err(err(codes::UNKNOWN_SKU, format!("knobs for {sku:?}")));
            }
            let mut ids = BTreeSet::new();
            for o in opts {
                if !ids.insert(o.id.as_str()) {
                    return Err(err(codes::DUPLICATE, format!("knob {sku}/{}", o.id)));
                }
                if o.delta_cents < 0 {
                    return Err(err(codes::NEGATIVE, format!("knob {sku}/{}", o.id)));
                }
            }
        }
        let mut combo_ids = BTreeSet::new();
        for c in &self.combos {
            if !combo_ids.insert(c.id.as_str()) {
                return Err(err(codes::DUPLICATE, format!("combo {:?}", c.id)));
            }
            if c.off_bps > BPS_ONE {
                return Err(err(codes::BAD_BPS, format!("combo {} off_bps", c.id)));
            }
            let set: BTreeSet<&str> = c.skus.iter().map(String::as_str).collect();
            if c.skus.len() < 2 || set.len() != c.skus.len() {
                return Err(err(
                    codes::BAD_COMBO,
                    format!("combo {} needs 2+ distinct skus", c.id),
                ));
            }
            if let Some(s) = c.skus.iter().find(|s| !skus.contains(s.as_str())) {
                return Err(err(codes::UNKNOWN_SKU, format!("combo {} sku {s:?}", c.id)));
            }
        }
        Ok(())
    }

    pub fn item(&self, sku: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.sku == sku)
    }

    pub fn knob(&self, sku: &str, id: &str) -> Option<&KnobOption> {
        self.knobs.get(sku)?.iter().find(|o| o.id == id)
    }
}
