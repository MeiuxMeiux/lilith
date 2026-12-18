//! The host port for the routes: who is calling (session, CSRF and step-up from the
//! head), live RBAC, the settings read live, a rate limit, the bot check on the public
//! checkout form, random guest tokens. The audit chain is the store handle's host-installed sink. The plugin never reads
//! sessions, tokens or the settings table itself.

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use serde_json::Value;

/// Catalog, variant and stock edits.
pub const CATALOG_PERM: &str = "commerce.catalog";
/// Order transitions and fulfilment.
pub const FULFIL_PERM: &str = "commerce.fulfil";
/// Payment status and refunds (also needs a fresh step-up).
pub const FINANCE_PERM: &str = "commerce.finance";

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
    /// A step-up within the host's window (5 minutes).
    pub stepped_up: bool,
}

/// What the bot check decided about one checkout submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bot {
    /// Looks human: go on.
    Pass,
    /// A trap fired or it scored as spam: refuse.
    Refuse,
    /// Over a rate cap: 429, retry after this many ms.
    Limited(u64),
}

/// Host services for the routes.
pub trait Host: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// Does `member` hold `perm` right now (RBAC read live, never a token)?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// The newest saved settings JSON for the plugin, read on every request.
    fn settings(&self) -> Option<String>;
    /// The kernel token bucket for public writes: `Err(ms)` = 429.
    fn throttle(&self, req: &Request) -> Result<(), u64>;
    /// Hidden form fields (time token, nonce) for the checkout form.
    fn form(&self) -> Vec<(String, String)>;
    /// The bot check over the posted form fields (`head` carries the client address).
    fn bot(&self, head: &Parts, fields: &[(String, String)]) -> Bot;
    /// A fresh random guest cart token (at least 32 url-safe characters).
    fn token(&self) -> Option<String>;
}

/// Live shop settings (defaults when missing or malformed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shop {
    pub currency: String,
    /// Flat manual shipping in cents (`None` = free).
    pub flat_shipping: Option<i64>,
    /// Largest quantity a single cart line may hold.
    pub max_qty: u32,
}

impl Default for Shop {
    fn default() -> Self {
        Self {
            currency: "USD".into(),
            flat_shipping: None,
            max_qty: 99,
        }
    }
}

/// Settings JSON -> [`Shop`]: each known key overrides the default.
pub fn shop_from(json: Option<&str>) -> Shop {
    let mut s = Shop::default();
    let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
        return s;
    };
    if let Some(c) = v.get("currency").and_then(Value::as_str) {
        if lilith_pay::Currency::parse(c).is_ok() {
            s.currency = c.to_owned();
        }
    }
    if let Some(f) = v.get("flat_shipping_cents").and_then(Value::as_i64) {
        s.flat_shipping = (f > 0).then_some(f);
    }
    if let Some(q) = v.get("max_qty").and_then(Value::as_u64) {
        s.max_qty = u32::try_from(q.clamp(1, 999)).unwrap_or(99);
    }
    s
}
