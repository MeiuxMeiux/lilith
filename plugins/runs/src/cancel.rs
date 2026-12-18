//! Cancel by policy (addendum §6). Rules are policy data ([`crate::policy`]); a cancel
//! follows the version the seat was booked under: at or before the cutoff the early rule
//! (refund or credit, guardian's choice), after it the late rule (credit only by default),
//! a no-show the no-show rule (nothing by default). Credit is the amount paid.

use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::model::{Error, Result, Seat};
use crate::policy_rules::{rules_for, Rules};
use crate::{credit, run, tx, waitlist, Runs};

/// What the guardian asks for when the rule lets them choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    Refund,
    Credit,
}

/// What a cancel or no-show produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub seat: Seat,
    pub refund_cents: i64,
    pub credit_cents: i64,
}

fn seat_rules(t: &Conn<'_>, seat: &str) -> Result<(Seat, Rules, run::Run)> {
    let s = tx::seat(t, seat)?;
    let (v,) = t.one::<(i64,)>(
        "SELECT policy_version FROM runs_seats WHERE id = ?1",
        [seat],
    )?;
    let r = run::get(t, &s.run)?;
    Ok((s, rules_for(t, v)?, r))
}

impl Runs {
    /// The guardian (or staff) cancels a live seat under its accepted policy version.
    /// Asking for a refund the rule does not give is refused (nothing changes).
    pub fn cancel_as(&self, seat: &str, want: Want, by: &str) -> Result<Outcome> {
        self.cancel_pick(seat, Some(want), by)
    }

    /// [`Self::cancel_as`] with the choice optional (the guardian route): no choice takes
    /// the refund where the rule offers one, else what the rule gives.
    pub fn cancel_pick(&self, seat: &str, want: Option<Want>, by: &str) -> Result<Outcome> {
        let now = self.now();
        self.db.write(|t| {
            let (s, p, r) = match seat_rules(t, seat) {
                Ok(v) => v,
                Err(e) => return crate::model::split(Err(e)),
            };
            if !["held", "pending_checks", "confirmed"].contains(&s.state.as_str()) {
                return Ok(Err(Error::State));
            }
            let early = (r.starts_ms - now).div_euclid(3_600_000) >= p.cutoff_hours;
            let rule = if early {
                p.early.as_str()
            } else {
                p.late.as_str()
            };
            let want = want.unwrap_or(match rule {
                "refund_or_credit" | "refund" => Want::Refund,
                _ => Want::Credit,
            });
            let give = match rule {
                "refund_or_credit" => Some(want),
                "refund" => Some(Want::Refund),
                "credit" => Some(Want::Credit),
                _ => None,
            };
            if want == Want::Refund && give != Some(Want::Refund) {
                return Ok(Err(Error::Invalid(format!("refund not offered ({rule})"))));
            }
            let refund = if give == Some(Want::Refund) {
                s.paid_cents
            } else {
                0
            };
            t.execute(
                "UPDATE runs_seats SET state = 'cancelled', hold_until = NULL, refund_cents = ?2,
                 updated_ms = ?3 WHERE id = ?1",
                (seat, refund, now),
            )?;
            let credit = match give {
                Some(Want::Credit) => {
                    let k = format!("cancel:{seat}");
                    credit::grant(t, &s, s.paid_cents, &k, "cancel", p.credit_months, by, now)?
                }
                _ => 0,
            };
            let note = format!("{rule} refund {refund} credit {credit}");
            tx::event(
                t,
                seat,
                "cancel",
                Some(&s.state),
                "cancelled",
                by,
                &note,
                now,
            )?;
            waitlist::settle(t, self, &r, now).map_err(crate::model::store)?;
            let seat = tx::seat(t, seat).map_err(crate::model::store)?;
            Ok(Ok(Outcome {
                seat,
                refund_cents: refund,
                credit_cents: credit,
            }))
        })?
    }

    /// Staff mark a seat a no-show once the run has started; the rule decides any credit.
    pub fn no_show(&self, seat: &str, by: &str) -> Result<Outcome> {
        let now = self.now();
        self.db.write(|t| {
            let (s, p, r) = match seat_rules(t, seat) {
                Ok(v) => v,
                Err(e) => return crate::model::split(Err(e)),
            };
            let q = "SELECT COUNT(*) FROM runs_events WHERE seat_id = ?1 AND action = 'no_show'";
            let (seen,) = t.one::<(i64,)>(q, [seat])?;
            if s.state != "confirmed" || now < r.starts_ms || seen > 0 {
                return Ok(Err(Error::State));
            }
            let credit = if p.no_show == "credit" {
                let k = format!("noshow:{seat}");
                credit::grant(t, &s, s.paid_cents, &k, "no_show", p.credit_months, by, now)?
            } else {
                0
            };
            let note = format!("{} credit {credit}", p.no_show);
            tx::event(t, seat, "no_show", Some(&s.state), &s.state, by, &note, now)?;
            Ok(Ok(Outcome {
                seat: s,
                refund_cents: 0,
                credit_cents: credit,
            }))
        })?
    }
}
