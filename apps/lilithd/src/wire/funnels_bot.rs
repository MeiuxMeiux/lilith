//! The funnels capture guard (F8-07): an own Anansi guard like intake's (time token at
//! least 1.5 s old, single-use nonce, rate, score) over every funnel's capture POST,
//! keyed on one route ([`CAPTURE`]) since the path carries the funnel slug.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, OnceLock};

use lilith_anansi::{Anansi, Held, Outcome, PolicySet, Verdict};
use lilith_kernel::limits::{Clock, Salt, SystemClock};
use lilith_store::Store;

/// The guard's route key (every `POST /p/funnels/{slug}/{pos}`).
pub const CAPTURE: &str = "/p/funnels/capture";
const POLICY: &str = r#"
trusted_proxies = []

[routes."/p/funnels/capture"]
max_bytes = 8192
min_ms = 1500
pad_ms = 0
rate.ip = { burst = 6, per_sec = 0.02 }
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

/// Hidden fields for the capture form.
pub fn form(guard: &Anansi) -> Vec<(String, String)> {
    let Some(t) = guard.issue(CAPTURE) else {
        return Vec::new();
    };
    let mut f = vec![("_t".to_owned(), t.time), ("_n".to_owned(), t.nonce)];
    f.extend(t.pow.map(|p| ("_pc".to_owned(), p)));
    f
}

/// A person (ham or borderline); spam, traps, bad tokens and rate floods are not.
pub fn human(guard: &Anansi, ip: Option<IpAddr>, form: &[(String, String)]) -> bool {
    let ip = ip.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let v = match guard.judge(CAPTURE, form, ip) {
        Some(Outcome::Pass(v)) => v,
        Some(Outcome::Hold(s)) => s.verdict,
        Some(Outcome::Limited(_) | Outcome::Fake) | None => Verdict::Tarpit,
    };
    matches!(v, Verdict::Ham | Verdict::Suspect)
}
