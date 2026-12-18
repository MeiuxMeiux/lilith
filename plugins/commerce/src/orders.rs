//! Orders: a draft collects lines; `place` checks the purchase rules, reserves stock
//! and copies the sale snapshot (sku, title, options, unit price, qty, tax group) into
//! `commerce_order_lines`, all in one `BEGIN IMMEDIATE`. Every check runs before the
//! first write, so a refusal leaves nothing behind.

use lilith_pay::{rules, Currency};
use lilith_store::Ulid;

use crate::catalog::unknown;
use crate::error::{invalid, CommerceError, Result};
use crate::machine::State;
use crate::model::Commerce;
use crate::place_tx::{place_in, Place};
use crate::stock::sweep;
use crate::view::for_sale;

pub(crate) use crate::order_tx::{draft_lines, event, set_state, state_of};

impl Commerce {
    /// A new draft order for `buyer` in `currency`.
    pub fn create_order(&self, buyer: &str, currency: Currency) -> Result<Ulid> {
        if buyer.is_empty() {
            return invalid("empty buyer");
        }
        let now = self.now()?;
        let id = Ulid::new();
        self.store.write(|t| {
            t.execute(
                "INSERT INTO commerce_orders (id, buyer, currency, state, created_ms)
                 VALUES (?1, ?2, ?3, 'draft', ?4)",
                (id, buyer, currency.code(), now),
            )?;
            event(t, id, "state", None, "draft", now)
        })?;
        Ok(id)
    }

    /// Set a draft line's quantity (0 removes it). Only drafts take line changes.
    pub fn set_line(&self, order: Ulid, variant: Ulid, n: u32) -> Result<()> {
        let now = self.now()?;
        self.store.write(|t| {
            match state_of(t, order)? {
                None => return Ok(Err(unknown("order", order))),
                Some(State::Draft) => {}
                Some(s) => {
                    return Ok(Err(CommerceError::Invalid(format!(
                        "order is {}",
                        s.as_str()
                    ))))
                }
            }
            if for_sale(t, variant)?.is_none() {
                return Ok(Err(unknown("variant", variant)));
            }
            t.execute(
                "INSERT INTO commerce_draft_lines (order_id, variant_id, qty, set_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                (order, variant, i64::from(n), now),
            )?;
            Ok(Ok(()))
        })?
    }

    /// Draft -> placed: rules, stock and snapshot, or a typed refusal and no change.
    pub fn place(
        &self,
        order: Ulid,
        r: &rules::Rules,
        buyer: &rules::Buyer,
        h: &rules::History,
    ) -> Result<()> {
        let now = self.now()?;
        let exp = self.expiry(now)?;
        self.store.write(|t| {
            sweep(t, now)?;
            place_in(t, order, &Place { r, buyer, h }, now, exp)
        })?
    }
}
