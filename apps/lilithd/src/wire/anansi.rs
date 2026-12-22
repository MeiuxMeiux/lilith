//! W3-06b: Anansi (lilith-anansi) mounted in front of the public POSTs. [`POLICY`] is the
//! embedded `policy.toml`: the mail subscribe form runs the full stack (size, honeypot,
//! time token + nonce, rate, score, hold); passphrase/passkey sign-in, step-up, recovery-add
//! and link redeem run size cap + rate only (`kind = "auth"`: an honest 413/429, never a
//! fake); member sign-up begin runs the full stack (GET hands out its fields), finish is auth.
//! Client IP: the trusted-proxy rule (config `trusted_proxies`, set once at boot by
//! [`set_proxies`]; empty = the TCP peer is the client and `X-Forwarded-For` is never read;
//! every XFF line is read, via `limits::forwarded`). Every lilithd limiter comes from
//! [`limiter`] with the same list. [`mount`] also rewrites `ConnectInfo` to
//! that client for every handler, and hands the subscribe form its hidden fields through
//! request headers it strips from outside requests (plugin `lists::form`).

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderValue, Method};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::Router;
use lilith_anansi::{Anansi, Held, PolicySet};
use lilith_kernel::limits::{forwarded, Clock, Limit, Proxies, RateLimit, Salt, SystemClock};
use lilith_store::Store;

/// The guarded subscribe POST (plugin mount + form path).
pub const SUBSCRIBE: &str = "/p/mail/lists/subscribe";
/// Member sign-up (W5-08): POST guarded; its GET gets the hidden fields (like SUBSCRIBE).
pub const SIGNUP: &str = "/admin/api/auth/sign-up/begin";
pub const GUARD_HEADER: &str = "x-lilith-guard";
const TRAP_HEADER: &str = "x-lilith-guard-trap";
/// The embedded policy. Auth caps sit above the kernel limiters on those routes, so the
/// kernel's own `rate_limited` answer still comes first for a single client.
pub const POLICY: &str = include_str!("anansi_policy.toml");

/// The policy set + SEC-A7 sign-in rows; subscribe success shaped like the handler's.
pub fn policy() -> Result<PolicySet, String> {
    use crate::auth::{app_handoff, gate};
    let text = format!("{POLICY}{}{}", gate::ANANSI, app_handoff::ANANSI);
    let mut set = PolicySet::from_toml(&text).map_err(|e| e.to_string())?;
    #[cfg(feature = "mail")]
    if let Some(p) = set.routes.get_mut(SUBSCRIBE) {
        use lilith_plugin_mail::lists::form;
        p.success_status = 200;
        p.success_type = form::SUBSCRIBED_TYPE.into();
        p.success_body = form::SUBSCRIBED_BODY.into();
    }
    #[cfg(not(feature = "mail"))]
    set.routes.remove(SUBSCRIBE);
    Ok(set)
}

static PROXIES: OnceLock<(Vec<String>, Proxies)> = OnceLock::new();

/// Boot: the config's `trusted_proxies`, set once per process. A bad entry fails boot; a
/// repeat with the same list is a no-op, a different list is an error (never overwrites).
pub fn set_proxies(list: &[String]) -> Result<(), String> {
    let parsed = Proxies::parse(list).map_err(|e| format!("trusted_proxies: {e}"))?;
    let (set, _) = PROXIES.get_or_init(|| (list.to_vec(), parsed));
    (set.as_slice() == list)
        .then_some(())
        .ok_or_else(|| "trusted_proxies: already set to another list in this process".into())
}

fn proxies() -> (&'static [String], Proxies) {
    PROXIES.get().map_or((&[], Proxies::default()), |(l, p)| {
        (l.as_slice(), p.clone())
    })
}

/// Every lilithd rate limiter: fresh salt, 4096 keys, keyed on the trusted-proxy client.
pub fn limiter(limit: Limit) -> RateLimit {
    limiter_on(Arc::new(SystemClock), limit)
}

/// As [`limiter`] on an injected clock.
pub fn limiter_on(clock: Arc<dyn Clock>, limit: Limit) -> RateLimit {
    RateLimit::with_proxies(Salt::generate(), clock, limit, 4096, proxies().1)
}

static CLOCK: OnceLock<Arc<dyn Clock>> = OnceLock::new();

/// Test seam: the clock every later [`build`] uses (first call wins; `false` if one was
/// already set). Tests install a kernel `ManualClock` so the time token's `min_ms` passes
/// without sleeping. The server never calls it, so it runs on [`SystemClock`].
pub fn use_clock(clock: Arc<dyn Clock>) -> bool {
    CLOCK.set(clock).is_ok()
}

/// The guard over `store`'s held inbox (fresh salt per process).
pub fn build(store: &Store) -> Result<Anansi, String> {
    let held = Held::new(store.clone());
    let mut set = policy()?;
    set.trusted_proxies = proxies().0.to_vec();
    let clock = CLOCK
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(SystemClock));
    Anansi::new(&set, Salt::generate(), clock, held).map_err(|e| e.to_string())
}

/// Wrap `routes`: Anansi outermost (it reads the raw peer), then the client rewrite.
pub fn mount(routes: Router, a: &Anansi) -> Router {
    a.apply(routes.layer(from_fn_with_state(a.clone(), client)))
}

async fn client(State(a): State<Anansi>, mut req: Request, next: Next) -> Response {
    let fwd = forwarded(req.headers());
    if let Some(ConnectInfo(peer)) = req.extensions().get::<ConnectInfo<SocketAddr>>().copied() {
        let ip = a.client(peer.ip(), fwd.as_deref());
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(ip, peer.port())));
    }
    let h = req.headers_mut();
    h.remove(GUARD_HEADER);
    h.remove(TRAP_HEADER);
    let p = req.uri().path();
    let guarded = req.method() == Method::GET && (p == SUBSCRIBE || p == SIGNUP);
    if let Some(t) = guarded.then(|| a.issue(p)).flatten() {
        let mut pairs = vec![("_t", t.time), ("_n", t.nonce)];
        pairs.extend(t.pow.map(|p| ("_pc", p)));
        let enc = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(pairs)
            .finish();
        let h = req.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&enc) {
            h.insert(GUARD_HEADER, v);
        }
        h.insert(TRAP_HEADER, HeaderValue::from_static("website"));
    }
    next.run(req).await
}
