//! Placing a draft inside a caller's transaction: rules, stock and the sale snapshot.
//! Every check runs before the first write, so a refusal leaves nothing behind.

use lilith_pay::{rules, Status as Pay};
use lilith_store::{Conn, Ulid};

use crate::catalog::unknown;
use crate::error::{CommerceError, Tx};
use crate::machine::{next, Action, State};
use crate::orders::{draft_lines, set_state, state_of};
use crate::stock::{level_in, reserve_in};
use crate::view::for_sale;

/// What `place` checks a cart against.
pub(crate) struct Place<'a> {
    pub r: &'a rules::Rules,
    pub buyer: &'a rules::Buyer,
    pub h: &'a rules::History,
}

/// Draft -> placed. The caller has swept expired reservations.
pub(crate) fn place_in(t: &Conn<'_>, order: Ulid, p: &Place<'_>, now: i64, exp: i64) -> Tx<()> {
    let Some(from) = state_of(t, order)? else {
        return Ok(Err(unknown("order", order)));
    };
    if let Err(e) = next(from, Action::Place) {
        return Ok(Err(e));
    }
    let lines = draft_lines(t, order)?;
    if lines.is_empty() {
        return Ok(Err(CommerceError::Invalid("order has no lines".into())));
    }
    let mut sale = Vec::with_capacity(lines.len());
    for (variant, n) in &lines {
        let Some(s) = for_sale(t, *variant)?.filter(|s| s.sellable) else {
            return Ok(Err(CommerceError::NotSellable(variant.to_string())));
        };
        let l = level_in(t, *variant)?;
        if l.available < *n {
            let (v, available, asked) = (variant.to_string(), l.available, *n);
            return Ok(Err(CommerceError::Insufficient {
                variant: v,
                available,
                asked,
            }));
        }
        sale.push(s);
    }
    let cart = rules::Cart {
        lines: sale
            .iter()
            .zip(&lines)
            .map(|(s, (_, n))| rules::Line {
                sku: s.sku.clone(),
                category: s.category.clone(),
                qty: u32::try_from(*n).unwrap_or(u32::MAX),
                cents: s.unit_cents,
            })
            .collect(),
        buyer: p.buyer.clone(),
    };
    let blockers = rules::check(&cart, p.r, p.h);
    if !blockers.is_empty() {
        return Ok(Err(CommerceError::Blocked(
            blockers.iter().map(|b| b.code).collect(),
        )));
    }
    for (no, (s, (variant, n))) in (1_i64..).zip(sale.iter().zip(&lines)) {
        let res = match reserve_in(t, *variant, *n, Some(order), now, exp)? {
            Ok(res) => res,
            Err(e) => return Err(lilith_store::Error::Refused(e.to_string())),
        };
        t.execute(
            "INSERT INTO commerce_order_lines (order_id, line_no, variant_id, sku, title,
             options, category, tax_group, unit_cents, qty, reservation_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            rusqlite::params![
                order,
                no,
                variant,
                s.sku,
                s.title,
                s.options,
                s.category,
                s.tax_group,
                s.unit_cents,
                n,
                res
            ],
        )?;
    }
    set_state(t, order, from, State::Placed, now)?;
    crate::payment::write_pay_status(t, order, None, Pay::Pending, now)?;
    Ok(Ok(()))
}
