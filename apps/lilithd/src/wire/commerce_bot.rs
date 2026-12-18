//! The checkout bot check for commerce (W5-03c): an own Anansi guard (form kind:
//! honeypot, signed time token, single-use nonce, rate, score) over the public
//! `POST /p/commerce/checkout`. Hold and trap outcomes refuse honestly (no fake order).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

use axum::extract::ConnectInfo;
use axum::http::request::Parts;
use lilith_anansi::{Anansi, Held, Outcome, PolicySet};
use lilith_kernel::limits::{Clock, Salt, SystemClock};
use lilith_plugin_commerce::Bot;
use lilith_store::Store;

/// The guarded form (Anansi route key).
pub const CHECKOUT: &str = "/p/commerce/checkout";
/// The checkout form policy: the time token must be at least 1.5 s old.
pub const POLICY: &str = r#"
trusted_proxies = []

[routes."/p/commerce/checkout"]
max_bytes = 8192
min_ms = 1500
pad_ms = 0
rate.ip = { burst = 10, per_sec = 0.05 }
rate.global = { burst = 300, per_sec = 3.0 }
"#;

static CLOCK: OnceLock<Arc<dyn Clock>> = OnceLock::new();

/// Test seam: the clock every later guard uses (first call wins; `false` if set).
pub fn use_clock(clock: Arc<dyn Clock>) -> bool {
    CLOCK.set(clock).is_ok()
}

/// A fresh guard over `store`'s held inbox (fresh salt).
pub fn build(store: &Store) -> Result<Anansi, String> {
    let sys = || -> Arc<dyn Clock> { Arc::new(SystemClock) };
    let clock = CLOCK.get().cloned().unwrap_or_else(sys);
    let set = PolicySet::from_toml(POLICY).map_err(|e| e.to_string())?;
    Anansi::new(&set, Salt::generate(), clock, Held::new(store.clone())).map_err(|e| e.to_string())
}

/// Hidden fields for the checkout form.
pub fn form(guard: &Anansi) -> Vec<(String, String)> {
    let Some(t) = guard.issue(CHECKOUT) else {
        return Vec::new();
    };
    let mut f = vec![("_t".to_owned(), t.time), ("_n".to_owned(), t.nonce)];
    f.extend(t.pow.map(|p| ("_pc".to_owned(), p)));
    f
}

/// Judge one submission from the client in `head` (the rewritten `ConnectInfo`).
pub fn judge(guard: &Anansi, head: &Parts, fields: &[(String, String)]) -> Bot {
    let ip = head
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |c| c.0.ip());
    match guard.judge(CHECKOUT, fields, ip) {
        Some(Outcome::Pass(_)) => Bot::Pass,
        Some(Outcome::Limited(ms)) => Bot::Limited(ms),
        Some(Outcome::Hold(_) | Outcome::Fake) | None => Bot::Refuse,
    }
}
