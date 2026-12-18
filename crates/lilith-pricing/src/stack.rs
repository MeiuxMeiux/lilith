//! Apply the discount stack per line, then enforce the labour floor and the
//! client cap by trimming in reverse stack order.
use crate::discount::{Coupon, CouponKind, Policy};
use crate::round::bps_of;

/// One adjustment row: its source label and the cents it takes from each line.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub source: String,
    pub per_line: Vec<i64>,
}

pub(crate) struct Input<'a> {
    pub list: &'a [i64],
    pub labour: &'a [bool],
    pub subtotal: i64,
}

/// Rows in stack order (combos, then coupons by group order), already trimmed.
pub(crate) fn apply(
    inp: &Input<'_>,
    combo_rows: Vec<Row>,
    coupons: &[&Coupon],
    policy: &Policy,
) -> Vec<Row> {
    let n = inp.list.len();
    let mut net = inp.list.to_vec();
    let mut rows = Vec::new();
    for row in combo_rows {
        take(&mut net, &row);
        rows.push(row);
    }
    for c in coupons {
        let mut per_line = vec![0; n];
        match c.kind {
            CouponKind::PctBps => {
                let bps = u32::try_from(c.value).unwrap_or(0);
                for (j, off) in per_line.iter_mut().enumerate() {
                    *off = bps_of(net[j], bps);
                }
            }
            CouponKind::FixedCents => {
                let mut left = c.value;
                for (j, off) in per_line.iter_mut().enumerate() {
                    *off = left.min(net[j]);
                    left -= *off;
                }
            }
        }
        let row = Row {
            source: format!("coupon:{}", c.code),
            per_line,
        };
        take(&mut net, &row);
        rows.push(row);
    }
    floor(inp, &mut net, &mut rows, policy.labour_floor_bps);
    if let Some(cap) = policy.cap_bps {
        cap_total(inp.subtotal, &mut rows, cap);
    }
    rows
}

fn take(net: &mut [i64], row: &Row) {
    for (v, off) in net.iter_mut().zip(&row.per_line) {
        *v -= off;
    }
}

/// Each labour line keeps `floor_bps` of its list total; give back from the
/// last-applied row first.
fn floor(inp: &Input<'_>, net: &mut [i64], rows: &mut [Row], floor_bps: u32) {
    for (j, (&list, &labour)) in inp.list.iter().zip(inp.labour).enumerate() {
        if !labour {
            continue;
        }
        let min = bps_of(list, floor_bps);
        let mut excess = min - net[j];
        for row in rows.iter_mut().rev() {
            if excess <= 0 {
                break;
            }
            let back = excess.min(row.per_line[j]);
            row.per_line[j] -= back;
            net[j] += back;
            excess -= back;
        }
    }
}

/// Total off never exceeds `cap_bps` of the subtotal; trim the last row first,
/// and within a row the last line first. Trimming only returns money, so the
/// floor stays satisfied.
fn cap_total(subtotal: i64, rows: &mut [Row], cap_bps: u32) {
    let max_off = bps_of(subtotal, cap_bps);
    let off: i64 = rows.iter().flat_map(|r| r.per_line.iter()).sum();
    let mut excess = off - max_off;
    for row in rows.iter_mut().rev() {
        for v in row.per_line.iter_mut().rev() {
            if excess <= 0 {
                return;
            }
            let back = excess.min(*v);
            *v -= back;
            excess -= back;
        }
    }
}
