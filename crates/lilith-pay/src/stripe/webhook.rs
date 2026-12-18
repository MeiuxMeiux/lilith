//! Webhook intake: verify, then replay guard, then apply. Signature or timestamp failures
//! are 400 and touch nothing. A seen event id is 200 and touches nothing. Unknown event
//! types are 200 no-ops. A paid session moves our payment to captured only if its id,
//! mode, currency and amount all match what we authorized; otherwise 400, untouched.
//! Outcomes carry no payload text: callers log the outcome, never the body.
use super::seen::Seen;
use super::sig::{verify, SigError, Signer};
use crate::driver::PaymentId;
use crate::ledger::Ledger;
use crate::money::{Currency, Money};
use crate::status::Status;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    BadSignature,
    Stale,
    Malformed,
    Duplicate,
    Ignored,
    Applied,
    Refused(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub status: u16,
    pub outcome: Outcome,
}

#[derive(Debug)]
pub struct Webhook {
    pub ledger: Arc<dyn Ledger>,
    pub seen: Arc<dyn Seen>,
    pub test_mode: bool,
}

fn v(status: u16, outcome: Outcome) -> Verdict {
    Verdict { status, outcome }
}

impl Webhook {
    /// Handle one delivery: the raw body, its `Stripe-Signature` header, unix `now`.
    pub fn handle(&self, signer: &dyn Signer, header: &str, body: &[u8], now: i64) -> Verdict {
        match verify(signer, header, body, now) {
            Ok(()) => {}
            Err(SigError::Stale) => return v(400, Outcome::Stale),
            Err(SigError::Malformed) => return v(400, Outcome::Malformed),
            Err(_) => return v(400, Outcome::BadSignature),
        }
        let Ok(ev) = serde_json::from_slice::<Value>(body) else {
            return v(400, Outcome::Malformed);
        };
        let (Some(id), Some(kind)) = (ev["id"].as_str(), ev["type"].as_str()) else {
            return v(400, Outcome::Malformed);
        };
        if self.seen.seen(id) {
            return v(200, Outcome::Duplicate);
        }
        if ev["livemode"].as_bool() != Some(!self.test_mode) {
            return v(400, Outcome::Refused("mode mismatch"));
        }
        let obj = &ev["data"]["object"];
        let out = match kind {
            "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
                self.paid(obj)
            }
            "checkout.session.expired" => self.expired(obj),
            _ => Outcome::Ignored,
        };
        if matches!(
            out,
            Outcome::Applied | Outcome::Ignored | Outcome::Duplicate
        ) {
            self.seen.remember(id);
            return v(200, out);
        }
        v(400, out)
    }

    fn paid(&self, o: &Value) -> Outcome {
        if o["payment_status"].as_str() != Some("paid") {
            return Outcome::Ignored; // async methods settle later in their own event
        }
        let Some(pid) = o["client_reference_id"].as_str() else {
            return Outcome::Ignored; // not a session we opened
        };
        let Ok(mut p) = self.ledger.get(&PaymentId(pid.to_owned())) else {
            return Outcome::Ignored;
        };
        let intent = o["payment_intent"].as_str().unwrap_or("");
        let cur = o["currency"].as_str().unwrap_or("").to_ascii_uppercase();
        let (Some(total), Ok(cur)) = (o["amount_total"].as_i64(), Currency::parse(&cur)) else {
            return Outcome::Refused("malformed session");
        };
        if p.status() != Status::Pending {
            let same = p.operator_ref() == Some(intent) && !intent.is_empty();
            return if same {
                Outcome::Duplicate
            } else {
                Outcome::Refused("not pending")
            };
        }
        if intent.is_empty() {
            return Outcome::Refused("no payment intent");
        }
        if cur != p.currency() {
            return Outcome::Refused("currency mismatch");
        }
        if Money(total) != p.authorized() {
            return Outcome::Refused("amount mismatch");
        }
        let step = p
            .authorize()
            .and_then(|()| p.capture(Money(total), cur, intent));
        match step.and_then(|()| self.ledger.update(p)) {
            Ok(()) => Outcome::Applied,
            Err(_) => Outcome::Refused("ledger"),
        }
    }

    fn expired(&self, o: &Value) -> Outcome {
        let pid = o["client_reference_id"].as_str().unwrap_or("");
        match self.ledger.get(&PaymentId(pid.to_owned())) {
            Ok(mut p) if p.status() == Status::Pending => {
                match p.void().and_then(|()| self.ledger.update(p)) {
                    Ok(()) => Outcome::Applied,
                    Err(_) => Outcome::Refused("ledger"),
                }
            }
            _ => Outcome::Ignored,
        }
    }
}
