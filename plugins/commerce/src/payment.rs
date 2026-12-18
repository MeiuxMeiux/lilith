//! An order's payment status has exactly one writer: [`Commerce::payment`], which only
//! accepts a step `lilith_pay::Status::can_go` allows and appends an event row in the
//! same transaction. There is no public setter, no public field and no raw store.
//!
//! The raw writer is crate-private:
//! ```compile_fail
//! use lilith_plugin_commerce::payment::write_pay_status;
//! ```
//! An order's fields are private (read through getters only):
//! ```compile_fail
//! fn f(o: &mut lilith_plugin_commerce::Order) { o.pay = Some(lilith_pay::Status::Captured); }
//! ```
//! The store handle is crate-private, so no caller can UPDATE the column directly:
//! ```compile_fail
//! fn f(c: &lilith_plugin_commerce::Commerce) { let _ = &c.store; }
//! ```

use lilith_pay::{codes, PayError, Status as Pay};
use lilith_store::{Conn, Ulid};

use crate::catalog::unknown;
use crate::error::{refuse, CommerceError, Result, Tx};
use crate::machine::parse_pay;
use crate::model::Commerce;
use crate::orders::event;

impl Commerce {
    /// Move the order's payment status to `to` (a legal `lilith_pay` step), or refuse.
    /// Orders get `pending` when placed; drafts have no payment yet.
    pub fn payment(&self, order: Ulid, to: Pay) -> Result<()> {
        self.store.write(|t| self.payment_in(t, order, to))?
    }

    /// [`Commerce::payment`] inside the caller's write transaction.
    pub(crate) fn payment_in(&self, t: &Conn<'_>, order: Ulid, to: Pay) -> Tx<()> {
        let now = refuse!(self.now());
        {
            let row = t.opt::<(Option<String>,)>(
                "SELECT pay_status FROM commerce_orders WHERE id = ?1",
                [order],
            )?;
            let Some((cur,)) = row else {
                return Ok(Err(unknown("order", order)));
            };
            let Some(from) = cur.as_deref().and_then(parse_pay) else {
                return Ok(Err(CommerceError::Invalid(
                    "order has no payment yet".into(),
                )));
            };
            if !from.can_go(to) {
                let msg = format!("{} -> {}", from.as_str(), to.as_str());
                return Ok(Err(PayError::new(codes::ILLEGAL, msg).into()));
            }
            write_pay_status(t, order, Some(from), to, now)?;
            Ok(Ok(()))
        }
    }
}

/// The only statement that writes `pay_status`. Callers have checked the step.
pub(crate) fn write_pay_status(
    t: &Conn<'_>,
    order: Ulid,
    from: Option<Pay>,
    to: Pay,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "UPDATE commerce_orders SET pay_status = ?2 WHERE id = ?1",
        (order, to.as_str()),
    )?;
    event(t, order, "payment", from.map(Pay::as_str), to.as_str(), now)
}
