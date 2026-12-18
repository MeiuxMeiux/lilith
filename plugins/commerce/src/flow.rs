//! Order transitions after placing. Each runs in one `BEGIN IMMEDIATE`: look up the
//! step in `TRANSITIONS`, check its payment guard, apply the stock side effect, set the
//! state and append the event. Checks run before writes, so a refusal changes nothing.
//!
//! Stock side effects: pay commits the order's reservations (an expired one is taken
//! again from available, or the step is refused); cancelling a placed order releases
//! them; cancelling a paid order puts the units back with an `adjust` move.

use lilith_store::{Conn, Ulid};

use crate::catalog::unknown;
use crate::error::{invalid, refuse, CommerceError, Result, Tx};
use crate::machine::{next, parse_pay, Action, State};
use crate::model::Commerce;
use crate::orders::{set_state, state_of};
use crate::stock::{close_in, level_in, mv, reserve_in, sweep};

impl Commerce {
    /// Apply `action` (anything but `Place`, which needs rules: see [`Commerce::place`]).
    pub fn act(&self, order: Ulid, action: Action) -> Result<State> {
        if action == Action::Place {
            return invalid("place an order with Commerce::place");
        }
        self.store.write(|t| self.act_in(t, order, action))?
    }

    /// [`Commerce::act`] inside the caller's write transaction.
    pub(crate) fn act_in(&self, t: &Conn<'_>, order: Ulid, action: Action) -> Tx<State> {
        if action == Action::Place {
            return Ok(invalid("place an order with Commerce::place"));
        }
        let now = refuse!(self.now());
        let exp = refuse!(self.expiry(now));
        {
            sweep(t, now)?;
            let Some(from) = state_of(t, order)? else {
                return Ok(Err(unknown("order", order)));
            };
            let step = match next(from, action) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            if let Some(needs) = step.needs_pay {
                let cur = t.one::<(Option<String>,)>(
                    "SELECT pay_status FROM commerce_orders WHERE id = ?1",
                    [order],
                )?;
                let have = cur.0.as_deref().and_then(parse_pay);
                if have != Some(needs) {
                    let have = have.map_or("none", |p| p.as_str());
                    let (action, needs) = (action.as_str(), needs.as_str());
                    return Ok(Err(CommerceError::PaymentGuard {
                        action,
                        needs,
                        have,
                    }));
                }
            }
            let lines = t.all::<(Ulid, i64, Ulid, String)>(
                "SELECT l.variant_id, l.qty, l.reservation_id, r.status FROM commerce_order_lines l
                 JOIN commerce_reservations r ON r.id = l.reservation_id
                 WHERE l.order_id = ?1 ORDER BY l.line_no",
                [order],
            )?;
            match (from, action) {
                (State::Placed, Action::Pay) => {
                    for (v, _, _, status) in &lines {
                        let again: i64 = lines
                            .iter()
                            .filter(|l| l.0 == *v && l.3 != "reserved")
                            .map(|l| l.1)
                            .sum();
                        let available = level_in(t, *v)?.available;
                        if status != "reserved" && available < again {
                            let variant = v.to_string();
                            return Ok(Err(CommerceError::Insufficient {
                                variant,
                                available,
                                asked: again,
                            }));
                        }
                    }
                    for (v, n, res, status) in &lines {
                        let res = if status == "reserved" {
                            *res
                        } else {
                            reserve_in(t, *v, *n, Some(order), now, exp)?.map_err(refused)?
                        };
                        close_in(t, res, "committed", now)?.map_err(refused)?;
                    }
                }
                (State::Placed, Action::Cancel) => {
                    for (_, _, res, status) in &lines {
                        if status == "reserved" {
                            close_in(t, *res, "released", now)?.map_err(refused)?;
                        }
                    }
                }
                (State::Paid, Action::Cancel) => {
                    let why = format!("cancelled order {order}");
                    for (v, n, _, _) in &lines {
                        mv(t, *v, "adjust", *n, None, &why, now)?;
                    }
                }
                _ => {}
            }
            set_state(t, order, from, step.to, now)?;
            Ok(Ok(step.to))
        }
    }
}

/// A refusal after the pre-checks is a bug: roll the whole transaction back.
fn refused(e: CommerceError) -> lilith_store::Error {
    lilith_store::Error::Refused(e.to_string())
}
