//! [`StripeDriver`]: authorize opens a Checkout Session (the buyer pays on Stripe; the
//! webhook captures), refund calls `/v1/refunds` and records only what Stripe accepted.
//! Every refusal we can see locally (off, currency, over-refund) is made before a call.
use super::{form, Call, Config, Wire, API, PROVIDER, SLUG};
use crate::driver::{Driver, PaymentId};
use crate::error::{codes, PayError};
use crate::ledger::Ledger;
use crate::money::{Currency, Money};
use crate::status::Payment;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// One checkout line: a name, a unit price in cents, a quantity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub unit: Money,
    pub qty: u32,
}

/// An open Checkout Session: Stripe's id and the hosted page to send the buyer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub payment: PaymentId,
    pub id: String,
    pub url: String,
}

#[derive(Debug)]
pub struct StripeDriver {
    pub(super) cfg: Config,
    pub(super) ledger: Arc<dyn Ledger>,
    pub(super) wire: Arc<dyn Wire>,
    pub(super) currencies: Vec<Currency>,
    pub(super) sessions: Mutex<BTreeMap<PaymentId, Session>>,
}

pub(super) fn err(code: &'static str, msg: &str) -> PayError {
    PayError::new(code, msg)
}

/// A 2xx JSON reply, or `pay.provider` naming the status and Stripe's error type only.
fn reply(status: u16, body: &[u8]) -> Result<Value, PayError> {
    let v: Value = serde_json::from_slice(body).map_err(|_| err(PROVIDER, "unreadable reply"))?;
    if (200..300).contains(&status) {
        return Ok(v);
    }
    let kind = v["error"]["type"].as_str().unwrap_or("unknown");
    Err(PayError::new(PROVIDER, format!("stripe {status} {kind}")))
}

impl StripeDriver {
    pub fn new(
        cfg: Config,
        ledger: Arc<dyn Ledger>,
        wire: Arc<dyn Wire>,
        cur: Vec<Currency>,
    ) -> Self {
        let sessions = Mutex::new(BTreeMap::new());
        StripeDriver {
            cfg,
            ledger,
            wire,
            currencies: cur,
            sessions,
        }
    }
    pub fn config(&self) -> &Config {
        &self.cfg
    }
    pub(super) fn on(&self) -> Result<(), PayError> {
        match self.cfg.enabled {
            true => Ok(()),
            false => Err(err(codes::DISABLED, "stripe is off until its key is set")),
        }
    }
    pub(super) fn call(
        &self,
        path: &str,
        form: Vec<(String, String)>,
        key: String,
    ) -> Result<Value, PayError> {
        let call = Call {
            url: format!("{API}{path}"),
            form,
            idempotency_key: key,
            key_name: self.cfg.key_name(),
        };
        let (status, body) = self.wire.send(&call)?;
        reply(status, &body)
    }
    /// Open a Checkout Session for `items`; the payment is pending until the webhook.
    pub fn checkout(
        &self,
        items: &[Item],
        currency: Currency,
        order_ref: &str,
    ) -> Result<Session, PayError> {
        self.on()?;
        if !self.supports_currency(currency) {
            return Err(err(codes::UNSUPPORTED, "currency not enabled for stripe"));
        }
        let mut total = Money(0);
        for it in items {
            let qty = i64::from(it.qty.max(1));
            let line = it
                .unit
                .positive()?
                .0
                .checked_mul(qty)
                .ok_or_else(|| err(codes::INVALID_AMOUNT, "overflow"))?;
            total = total.checked_add(Money(line))?;
        }
        let id = self.ledger.next_id(SLUG)?;
        self.ledger
            .insert(Payment::pending(id.clone(), total, currency, order_ref)?)?;
        let urls = (self.cfg.success_url.as_str(), self.cfg.cancel_url.as_str());
        let f = form::checkout(&id, items, currency, order_ref, urls);
        let v = self.call("/checkout/sessions", f, format!("checkout-{}", id.0));
        let v = v.inspect_err(|_| {
            let _ = self
                .ledger
                .get(&id)
                .and_then(|mut p| p.void().and_then(|()| self.ledger.update(p)));
        })?;
        let (Some(sid), Some(url)) = (v["id"].as_str(), v["url"].as_str()) else {
            return Err(err(PROVIDER, "session reply without id or url"));
        };
        let s = Session {
            payment: id.clone(),
            id: sid.to_owned(),
            url: url.to_owned(),
        };
        self.sessions
            .lock()
            .map_err(|_| err(codes::LEDGER, "poisoned"))?
            .insert(id, s.clone());
        Ok(s)
    }
    /// The session opened for `id` by this process, if any.
    pub fn session(&self, id: &PaymentId) -> Option<Session> {
        self.sessions.lock().ok()?.get(id).cloned()
    }
}
