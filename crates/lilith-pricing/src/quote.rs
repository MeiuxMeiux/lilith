//! Quote a cart: line totals (unit + knob deltas) * qty, best combo set, coupon
//! stack, labour floor, client cap. `total = subtotal - sum(adjustments)` exactly.
use crate::book::PriceBook;
use crate::combo;
use crate::discount::Policy;
use crate::error::{add, codes, PricingError, Result};
use crate::lines::price_lines;
use crate::stack::{self, Input, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineRequest {
    pub sku: String,
    pub qty: u32,
    #[serde(default)]
    pub knobs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuoteRequest {
    pub lines: Vec<LineRequest>,
    #[serde(default)]
    pub coupons: Vec<String>,
}

impl QuoteRequest {
    pub fn from_json(text: &str) -> Result<QuoteRequest> {
        serde_json::from_str(text).map_err(|e| PricingError::new(codes::DECODE, e.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PricedLine {
    pub sku: String,
    pub qty: u32,
    /// Unit price plus knob deltas.
    pub unit_cents: i64,
    pub list_cents: i64,
    pub net_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adjustment {
    pub source: String,
    pub cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    pub lines: Vec<PricedLine>,
    pub subtotal_cents: i64,
    pub adjustments: Vec<Adjustment>,
    pub total_cents: i64,
}

/// Price a request against a validated book and policy.
pub fn quote(book: &PriceBook, req: &QuoteRequest, policy: &Policy) -> Result<Quote> {
    book.validate()?;
    policy.validate()?;
    let coupons = policy.resolve(&req.coupons)?;
    let (mut lines, labour) = price_lines(book, req)?;
    let list: Vec<i64> = lines.iter().map(|l| l.list_cents).collect();
    let subtotal = list.iter().try_fold(0i64, |a, b| add(a, *b, "subtotal"))?;
    let skus: Vec<&str> = lines.iter().map(|l| l.sku.as_str()).collect();
    let combo_rows = combo::best(&skus, &list, &book.combos)?
        .into_iter()
        .map(|u| {
            let mut per_line = vec![0; list.len()];
            for (j, off) in u.lines {
                per_line[j] = off;
            }
            Row {
                source: format!("combo:{}", book.combos[u.combo].id),
                per_line,
            }
        })
        .collect();
    let inp = Input {
        list: &list,
        labour: &labour,
        subtotal,
    };
    let rows = stack::apply(&inp, combo_rows, &coupons, policy);
    for row in &rows {
        for (line, off) in lines.iter_mut().zip(&row.per_line) {
            line.net_cents -= off;
        }
    }
    let adjustments: Vec<Adjustment> = rows
        .into_iter()
        .map(|r| Adjustment {
            source: r.source,
            cents: r.per_line.iter().sum(),
        })
        .collect();
    let off: i64 = adjustments.iter().map(|a| a.cents).sum();
    let total = subtotal - off;
    let net_sum: i64 = lines.iter().map(|l| l.net_cents).sum();
    if total != net_sum || total < 0 || lines.iter().any(|l| l.net_cents < 0) {
        return Err(PricingError::new(
            codes::INVARIANT,
            "total != subtotal - adjustments",
        ));
    }
    Ok(Quote {
        lines,
        subtotal_cents: subtotal,
        adjustments,
        total_cents: total,
    })
}
