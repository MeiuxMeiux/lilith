//! Checkout's final writes (totals, redemption, driver choice, cart close) and the
//! frozen-totals reader.

use lilith_pay::Money;
use lilith_store::{Conn, Ulid};

use crate::error::Result;
use crate::model::Commerce;
use crate::revs::unknown;
use crate::totals::Totals;

/// Who checked out what, for [`freeze`].
pub(crate) struct Frozen<'a> {
    pub order: Ulid,
    pub cart: Ulid,
    pub owner: &'a str,
    pub region: &'a str,
    pub coupon: Option<Ulid>,
    pub driver: &'static str,
    pub totals: Totals,
}

pub(crate) fn freeze(t: &Conn<'_>, f: &Frozen<'_>, now: i64) -> lilith_store::Result<()> {
    let x = f.totals;
    let m = |v: Money| v.cents();
    t.execute(
        "INSERT INTO commerce_order_totals (order_id, coupon_id, region, subtotal,
         discount, tax, shipping, total) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            f.order,
            f.coupon,
            f.region,
            m(x.subtotal),
            m(x.discount),
            m(x.tax),
            m(x.shipping),
            m(x.total)
        ],
    )?;
    if let Some(id) = f.coupon {
        t.execute(
            "INSERT INTO commerce_coupon_redemptions (coupon_id, order_id, owner, at_ms)
             VALUES (?1, ?2, ?3, ?4)",
            (id, f.order, f.owner, now),
        )?;
    }
    t.execute(
        "INSERT INTO commerce_fulfilment_events (order_id, driver, kind, detail, at_ms)
         VALUES (?1, ?2, 'chosen', '', ?3)",
        (f.order, f.driver, now),
    )?;
    t.execute(
        "UPDATE commerce_carts SET status = 'checked_out', order_id = ?2, closed_ms = ?3
         WHERE id = ?1",
        (f.cart, f.order, now),
    )?;
    Ok(())
}

impl Commerce {
    /// The totals frozen at checkout.
    pub fn totals(&self, order: Ulid) -> Result<Totals> {
        let row = self.store.read(|t| {
            t.opt::<(i64, i64, i64, i64)>(
                "SELECT subtotal, discount, tax, shipping FROM commerce_order_totals
                 WHERE order_id = ?1",
                [order],
            )
        })?;
        let (s, d, tax, sh) = row.ok_or_else(|| unknown("order totals", order))?;
        let total = Money(s - d + tax + sh);
        let [subtotal, discount, tax, shipping] = [s, d, tax, sh].map(Money);
        Ok(Totals {
            subtotal,
            discount,
            tax,
            shipping,
            total,
        })
    }
}
