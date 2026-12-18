//! The intake bot check (W5-07c): an own Anansi guard (form kind: honeypot, signed time
//! token, single-use nonce, rate, score) over the public forms: the inquiry, the quote-link
//! booking and the date request (DS-14). The outcome becomes the plugin's verdict: a held (spam) inquiry
//! is stored as spam in the plugin's own table, a trap is `Tarpit`.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

use axum::extract::ConnectInfo;
use axum::http::request::Parts;
use lilith_anansi::{Anansi, Held, Outcome, PolicySet, Verdict};
use lilith_kernel::limits::{Clock, Salt, SystemClock};
use lilith_store::Store;

/// Guarded form keys (Anansi route keys).
pub const INQUIRY: &str = "/p/intake/inquiry";
pub const BOOK: &str = "/p/intake/book";
pub const REQUEST: &str = "/p/intake/request";
pub const CONTACT: &str = "/p/intake/contact";
/// Every form: the time token must be at least 1.5 s old.
pub const POLICY: &str = r#"
trusted_proxies = []

[routes."/p/intake/inquiry"]
max_bytes = 24576
min_ms = 1500
pad_ms = 0
rate.ip = { burst = 10, per_sec = 0.05 }
rate.global = { burst = 300, per_sec = 3.0 }

[routes."/p/intake/book"]
max_bytes = 4096
min_ms = 1500
pad_ms = 0
rate.ip = { burst = 10, per_sec = 0.05 }
rate.global = { burst = 300, per_sec = 3.0 }

[routes."/p/intake/request"]
max_bytes = 32768
min_ms = 1500
pad_ms = 0
rate.ip = { burst = 6, per_sec = 0.02 }
rate.global = { burst = 300, per_sec = 3.0 }

[routes."/p/intake/contact"]
max_bytes = 16384
min_ms = 1500
pad_ms = 0
rate.ip = { burst = 5, per_sec = 0.02 }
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

/// The form key for a plugin form kind (`inquiry` or `book`).
fn key(kind: &str) -> Option<&'static str> {
    match kind {
        "inquiry" => Some(INQUIRY),
        "book" => Some(BOOK),
        "request" => Some(REQUEST),
        "contact" => Some(CONTACT),
        _ => None,
    }
}

/// Hidden fields for the form `kind`.
pub fn form(guard: &Anansi, kind: &str) -> Vec<(String, String)> {
    let Some(t) = key(kind).and_then(|k| guard.issue(k)) else {
        return Vec::new();
    };
    let mut f = vec![("_t".to_owned(), t.time), ("_n".to_owned(), t.nonce)];
    f.extend(t.pow.map(|p| ("_pc".to_owned(), p)));
    f
}

/// Judge one submission; the form is picked by the request path (`.../book`,
/// `.../request`, else the inquiry). Anansi's own rate cap only flags (the host bucket already answers 429).
pub fn judge(guard: &Anansi, head: &Parts, fields: &[(String, String)]) -> Verdict {
    let ip = head
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |c| c.0.ip());
    let path = head.uri.path();
    let route = match () {
        _ if path.ends_with("/book") => BOOK,
        _ if path.ends_with("/request") => REQUEST,
        _ if path.ends_with("/contact") => CONTACT,
        _ => INQUIRY,
    };
    match guard.judge(route, fields, ip) {
        Some(Outcome::Pass(v)) => v,
        Some(Outcome::Hold(s)) => s.verdict,
        Some(Outcome::Limited(_)) => Verdict::Suspect,
        Some(Outcome::Fake) | None => Verdict::Tarpit,
    }
}
