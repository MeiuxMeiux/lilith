//! W8-06: the offer book's structural checks (split from offer.rs at its line cap).
use crate::error::{codes, PricingError as E, Result};
use crate::offer::{Offer, Row, ADDON};
use crate::round::BPS_ONE;
use std::collections::BTreeSet;

impl Offer {
    pub fn validate(&self) -> Result<()> {
        let r = &self.rates;
        if r.hourly_cents <= 0 {
            return Err(E::new(codes::NEGATIVE, "rates.hourly_cents"));
        }
        let discounts = [r.preset_discount_bp, r.custom_work_discount_bp];
        if discounts.iter().any(|&b| b > BPS_ONE) || r.specialist_factor_bp < BPS_ONE {
            return Err(E::new(codes::BAD_BPS, "rates"));
        }
        let groups: BTreeSet<&str> = ["core", "site", "studio", ADDON].into();
        let mut ids = BTreeSet::new();
        for e in &self.edition {
            if !ids.insert(e.id.as_str()) {
                return Err(E::new(codes::DUPLICATE, format!("edition {:?}", e.id)));
            }
            if let Some(g) = e.includes.iter().find(|g| !groups.contains(g.as_str())) {
                return Err(E::new(
                    codes::UNKNOWN_SKU,
                    format!("edition {} group {g:?}", e.id),
                ));
            }
            self.row(&e.base, &format!("edition {} base", e.id))?;
        }
        let mut mods = BTreeSet::new();
        for m in &self.module {
            if !mods.insert(m.id.as_str()) {
                return Err(E::new(codes::DUPLICATE, format!("module {:?}", m.id)));
            }
            if !groups.contains(m.edition.as_str()) {
                return Err(E::new(codes::UNKNOWN_SKU, format!("module {} group", m.id)));
            }
            self.row(&m.build, &format!("module {} build", m.id))?;
            self.row(&m.lilith, &format!("module {} lilith", m.id))?;
        }
        Ok(())
    }

    fn row(&self, row: &Row, what: &str) -> Result<()> {
        if row.hours < 0 || row.cents < 0 {
            return Err(E::new(codes::NEGATIVE, what));
        }
        if row.hours.checked_mul(self.rates.hourly_cents) != Some(row.cents) {
            return Err(E::new(
                codes::INVARIANT,
                format!("{what}: cents != hours * hourly_cents"),
            ));
        }
        Ok(())
    }
}

impl Offer {
    /// REL-03 (review-2 P1): the public view of the book. Keeps only rows whose own status is
    /// approved: an edition when its `base` is, a module when the row it bills is (`lilith`
    /// when ready, `build` when not). A half-approved book never shows a proposed price.
    pub fn published(&self) -> Offer {
        let mut o = self.clone();
        o.edition.retain(|e| e.base.approved());
        o.module
            .retain(|m| if m.ready { &m.lilith } else { &m.build }.approved());
        o
    }
}
