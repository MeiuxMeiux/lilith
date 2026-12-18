//! W8-06: the two-column `/build` receipt, computed from the offer book rows only.
//! Left column ("other stack"): every line's `build` row at the house factor, plus the
//! Rust/Tauri specialist figure (`specialist_factor_bp`). Right column ("Lilith"): base +
//! ready modules' `lilith` rows (the package), the preset discount on the package, and
//! not-ready modules billed at their `build` row as "custom build" (never discounted).
//! The left column is shown only when `meta.approved` and every line's build row is approved.
use crate::error::{add, codes, PricingError, Result};
use crate::offer::{Offer, ADDON};
use crate::round::bps_of;
use serde::Serialize;
use std::collections::BTreeSet;

/// One receipt line: what it costs elsewhere and what Lilith bills for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub id: String,
    pub name: String,
    pub build_cents: i64,
    pub lilith_cents: i64,
    /// `ready = false`: billed at the build row, labelled "custom build".
    pub custom: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Receipt {
    pub edition: String,
    /// The edition base first, then modules in book order.
    pub lines: Vec<Line>,
    pub alacarte_cents: i64,
    pub specialist_cents: i64,
    pub package_cents: i64,
    pub preset_off_cents: i64,
    pub custom_cents: i64,
    pub total_cents: i64,
    /// Show the "other stack" column (approved book and approved build rows only).
    pub show_other: bool,
}

fn unknown(detail: String) -> PricingError {
    PricingError::new(codes::UNKNOWN_SKU, detail)
}

/// The receipt for `edition` with `picks` (add-on module ids; only an edition that
/// includes the add-on group accepts them).
pub fn receipt(o: &Offer, edition: &str, picks: &[String]) -> Result<Receipt> {
    let e = o
        .edition(edition)
        .ok_or_else(|| unknown(format!("edition {edition:?}")))?;
    let picks: BTreeSet<&str> = picks.iter().map(String::as_str).collect();
    let takes_addons = e.includes.iter().any(|g| g == ADDON);
    for p in &picks {
        let ok = o.module.iter().any(|m| m.id == *p && m.edition == ADDON);
        if !ok || !takes_addons {
            return Err(unknown(format!("add-on {p:?} for edition {edition}")));
        }
    }
    let mut lines = vec![Line {
        id: "base".into(),
        name: format!("{} setup", e.name),
        build_cents: e.base.cents,
        lilith_cents: e.base.cents,
        custom: false,
    }];
    let mut approved = o.meta.approved && e.base.approved();
    for m in &o.module {
        let boxed = m.edition != ADDON && e.includes.contains(&m.edition);
        if !boxed && !picks.contains(m.id.as_str()) {
            continue;
        }
        approved &= m.build.approved();
        lines.push(Line {
            id: m.id.clone(),
            name: m.name.clone(),
            build_cents: m.build.cents,
            lilith_cents: if m.ready {
                m.lilith.cents
            } else {
                m.build.cents
            },
            custom: !m.ready,
        });
    }
    let (mut alacarte, mut package, mut custom) = (0i64, 0i64, 0i64);
    for l in &lines {
        alacarte = add(alacarte, l.build_cents, "a la carte")?;
        if l.custom {
            custom = add(custom, l.lilith_cents, "custom build")?;
        } else {
            package = add(package, l.lilith_cents, "package")?;
        }
    }
    let preset_off = bps_of(package, o.rates.preset_discount_bp);
    Ok(Receipt {
        edition: e.id.clone(),
        lines,
        alacarte_cents: bps_of(alacarte, o.rates.house_factor_bp),
        specialist_cents: bps_of(alacarte, o.rates.specialist_factor_bp),
        package_cents: package,
        preset_off_cents: preset_off,
        custom_cents: custom,
        total_cents: add(package - preset_off, custom, "total")?,
        show_other: approved,
    })
}
