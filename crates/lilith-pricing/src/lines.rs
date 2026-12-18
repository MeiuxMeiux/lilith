//! Line pricing: (unit + knob deltas) * qty, with strict sku, qty and knob checks.
use crate::book::PriceBook;
use crate::discount::LABOUR;
use crate::error::{add, codes, mul, PricingError, Result};
use crate::quote::{PricedLine, QuoteRequest};
use std::collections::BTreeSet;

/// Most lines one quote may carry (bounds the combo search).
pub const MAX_LINES: usize = 16;

/// Priced lines (net = list) and a per-line labour flag.
pub(crate) fn price_lines(
    book: &PriceBook,
    req: &QuoteRequest,
) -> Result<(Vec<PricedLine>, Vec<bool>)> {
    if req.lines.len() > MAX_LINES {
        return Err(PricingError::new(
            codes::TOO_MANY_LINES,
            format!("{} lines (max {MAX_LINES})", req.lines.len()),
        ));
    }
    let mut out = Vec::new();
    let mut labour = Vec::new();
    for l in &req.lines {
        let item = book
            .item(&l.sku)
            .ok_or_else(|| PricingError::new(codes::UNKNOWN_SKU, format!("{:?}", l.sku)))?;
        if l.qty == 0 || l.qty < item.min_qty.unwrap_or(1) {
            return Err(PricingError::new(
                codes::QTY,
                format!("{} x{}", l.sku, l.qty),
            ));
        }
        let mut seen = BTreeSet::new();
        let mut unit = item.unit_cents;
        for k in &l.knobs {
            let opt = book
                .knob(&l.sku, k)
                .ok_or_else(|| PricingError::new(codes::UNKNOWN_KNOB, format!("{}/{k}", l.sku)))?;
            if !seen.insert(k.as_str()) {
                return Err(PricingError::new(
                    codes::DUPLICATE,
                    format!("knob {}/{k}", l.sku),
                ));
            }
            unit = add(unit, opt.delta_cents, "unit price")?;
        }
        let list = mul(unit, i64::from(l.qty), "line total")?;
        out.push(PricedLine {
            sku: l.sku.clone(),
            qty: l.qty,
            unit_cents: unit,
            list_cents: list,
            net_cents: list,
        });
        labour.push(item.category == LABOUR);
    }
    Ok((out, labour))
}
