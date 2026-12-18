//! The report-a-problem bot check (W7-05b): an own Anansi guard (form kind: honeypot
//! `website`, signed time token, single-use nonce, proof of work, rate, score) over the
//! public `POST /p/tickets/new`. Only a pass files a ticket; hold and trap refuse honestly.
//! BETA-SEC-T4: the row's `pow_bits` (16 by default; the operator tunes it in this policy
//! row, 0 = off) makes every anonymous report cost a SHA-256 search; the report island
//! solves `_pc` into `_ps` with Web Crypto. A wrong, empty or replayed `_ps` is a trap (403).
//! BETA-SEC-T4b: a post with NO `_ps` (the form sent without script) is judged by the
//! same row with PoW off ([`Guard::nojs`], same salt, own rate buckets) and, on a pass,
//! kept in the Anansi held inbox (text fields only) until a moderator releases it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

use axum::extract::ConnectInfo;
use axum::http::request::Parts;
use lilith_anansi::{Anansi, Held, Outcome, PolicySet, Verdict};
use lilith_kernel::limits::{Clock, Salt, SystemClock};
use lilith_plugin_tickets::web::Hold;
use lilith_store::Store;

#[path = "tickets_held.rs"]
pub mod held;

/// The guarded form (Anansi route key).
pub const NEW: &str = "/p/tickets/new";
/// The report form policy: text fields only (shots are not judged); token >= 1.5 s old;
/// PoW of [`POW_BITS`] leading zero bits.
pub const POLICY: &str = r#"
trusted_proxies = []

[routes."/p/tickets/new"]
max_bytes = 40000
min_ms = 1500
pow_bits = 16
pad_ms = 0
rate.ip = { burst = 10, per_sec = 0.05 }
rate.global = { burst = 300, per_sec = 3.0 }
"#;

/// The PoW difficulty the [`POLICY`] row sets (kept in step by a test).
pub const POW_BITS: u32 = 16;

static CLOCK: OnceLock<Arc<dyn Clock>> = OnceLock::new();

/// Test seam: the clock every later guard uses (first call wins; `false` if set).
pub fn use_clock(clock: Arc<dyn Clock>) -> bool {
    CLOCK.set(clock).is_ok()
}

/// The two judges over one salt: the policy row as written, and the same row with PoW off
/// for posts that carry no solution at all.
#[derive(Debug, Clone)]
pub struct Guard {
    pow: Anansi,
    nojs: Anansi,
}

/// Fresh guards over `store`'s held inbox (one fresh salt for both).
pub fn build(store: &Store) -> Result<Guard, String> {
    let sys = || -> Arc<dyn Clock> { Arc::new(SystemClock) };
    let clock = CLOCK.get().cloned().unwrap_or_else(sys);
    let salt = Salt::generate();
    let one = |text: &str| -> Result<Anansi, String> {
        let set = PolicySet::from_toml(text).map_err(|e| e.to_string())?;
        let held = Held::new(store.clone());
        Anansi::new(&set, salt.clone(), clock.clone(), held).map_err(|e| e.to_string())
    };
    let nojs = POLICY.replace(&format!("pow_bits = {POW_BITS}"), "pow_bits = 0");
    Ok(Guard {
        pow: one(POLICY)?,
        nojs: one(&nojs)?,
    })
}

/// Hidden fields for the form; the honeypot is listed empty and must stay empty.
pub fn form(guard: &Guard) -> Vec<(String, String)> {
    let Some(t) = guard.pow.issue(NEW) else {
        return Vec::new();
    };
    let mut f = vec![("_t".to_owned(), t.time), ("_n".to_owned(), t.nonce)];
    f.extend(t.pow.map(|p| ("_pc".to_owned(), p)));
    f.push(("website".to_owned(), String::new()));
    f
}

fn ip(head: &Parts) -> IpAddr {
    head.extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |c| c.0.ip())
}

fn solved(fields: &[(String, String)]) -> bool {
    fields.iter().any(|(k, _)| k == "_ps")
}

/// True when one submission from the client in `head` passes (a solution is required).
pub fn judge(guard: &Guard, head: &Parts, fields: &[(String, String)]) -> bool {
    solved(fields)
        && matches!(
            guard.pow.judge(NEW, fields, ip(head)),
            Some(Outcome::Pass(_))
        )
}

/// A post with no `_ps` that passes every other check (or scores as spam) is kept in the
/// held inbox as its urlencoded text fields. Anything else, a failed write included, is
/// `Refused` (the plugin answers 403 bot), so "received" is never said of a lost post.
pub fn hold(guard: &Guard, head: &Parts, fields: &[(String, String)]) -> Hold {
    if solved(fields) || held::ticket(fields).is_none() {
        return Hold::Refused;
    }
    let (verdict, points, reason) = match guard.nojs.judge(NEW, fields, ip(head)) {
        Some(Outcome::Pass(v)) => (v, 0, "no_pow"),
        Some(Outcome::Hold(s)) => (s.verdict, s.points, "score"),
        Some(Outcome::Limited(ms)) => return Hold::Limited(ms.div_ceil(1000).max(1)),
        _ => return Hold::Refused,
    };
    let verdict = if verdict == Verdict::Ham {
        Verdict::Suspect
    } else {
        verdict
    };
    let body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish();
    let sys = || -> Arc<dyn Clock> { Arc::new(SystemClock) };
    let now = CLOCK.get().cloned().unwrap_or_else(sys).now_ms();
    let held = guard.nojs.held();
    match held.hold(NEW, verdict, points, reason, body.as_bytes(), now) {
        Ok(_) => Hold::Kept,
        Err(_) => Hold::Refused,
    }
}
