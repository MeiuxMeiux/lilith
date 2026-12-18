//! W5-04b receipts. The outbox is the payment event row [`crate::payment`]'s single
//! writer appends in the order's own transaction: a `captured` event is due a paid
//! receipt, a `refunded` event a refund receipt. The host relays due events into the
//! mail plugin keyed by [`Receipt::idem_key`] (one per order and kind), so a retried or
//! duplicate event never sends twice. A receipt is the frozen sale snapshot plus the
//! frozen totals, integer cents formatted as text; nothing is recomputed.

use lilith_pay::Money;
use lilith_store::Ulid;

use crate::catalog::unknown;
use crate::error::Result;
use crate::model::Commerce;
use crate::read::order_in;

#[path = "receipt_text.rs"]
mod text;
use text::line;
pub use text::money;

/// Which receipt an event is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paid,
    Refund,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Paid => "paid",
            Kind::Refund => "refund",
        }
    }
    fn of(pay: &str) -> Option<Self> {
        match pay {
            "captured" => Some(Kind::Paid),
            "refunded" => Some(Kind::Refund),
            _ => None,
        }
    }
}

/// One payment event that is due a receipt (`seq` = the event row, for a cursor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub seq: i64,
    pub order: Ulid,
    pub kind: Kind,
}

/// A receipt: who bought (`buyer` = `member:<id>` or `guest:<hash>`) and the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub kind: Kind,
    pub order: Ulid,
    pub buyer: String,
    pub currency: String,
    pub lines: Vec<String>,
    pub subtotal: String,
    pub discount: String,
    pub tax: String,
    pub shipping: String,
    pub total: String,
}

impl Commerce {
    /// Payment events after `after_seq` that are due a receipt, oldest first.
    pub fn receipts_due(&self, after_seq: i64, limit: u32) -> Result<Vec<Due>> {
        let rows = self.store.read(|t| {
            t.all::<(i64, Ulid, String)>(
                "SELECT seq, order_id, to_v FROM commerce_order_events
                 WHERE field = 'payment' AND to_v IN ('captured', 'refunded') AND seq > ?1
                 ORDER BY seq LIMIT ?2",
                (after_seq, limit),
            )
        })?;
        let due = |(seq, order, to): (i64, Ulid, String)| {
            Kind::of(&to).map(|kind| Due { seq, order, kind })
        };
        Ok(rows.into_iter().filter_map(due).collect())
    }

    /// The receipt of `order`: frozen snapshot lines and frozen checkout totals.
    pub fn receipt(&self, order: Ulid, kind: Kind) -> Result<Receipt> {
        let got = self.store.read(|t| {
            let Some(o) = order_in(t, order)? else {
                return Ok(None);
            };
            let head = t.opt::<(String, String)>(
                "SELECT buyer, currency FROM commerce_orders WHERE id = ?1",
                [order],
            )?;
            let sums = t.opt::<(i64, i64, i64, i64)>(
                "SELECT subtotal, discount, tax, shipping FROM commerce_order_totals
                 WHERE order_id = ?1",
                [order],
            )?;
            Ok(head.map(|h| (o, h, sums)))
        })?;
        let (o, (buyer, cur), sums) = got.ok_or_else(|| unknown("order", order))?;
        let (sub, disc, tax, ship) = match sums {
            Some(s) => s,
            None => (o.total()?.cents(), 0, 0, 0),
        };
        let total = sub - disc + tax + ship;
        let m = |c| money(&cur, Money(c));
        Ok(Receipt {
            kind,
            order,
            buyer,
            lines: o.lines().iter().map(|l| line(&cur, l)).collect(),
            subtotal: m(sub),
            discount: m(disc),
            tax: m(tax),
            shipping: m(ship),
            total: m(total),
            currency: cur,
        })
    }
}
