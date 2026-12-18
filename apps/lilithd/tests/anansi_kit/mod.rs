//! W3-06c shared kit (`mod anansi_kit;` beside `mod rig;`): one kernel `ManualClock`
//! per test binary, installed before any boot so the time token passes by `advance`.
//! Requests carry a `ConnectInfo` peer, as the server's connect-info service would.
#![allow(dead_code)]

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilith_kernel::limits::ManualClock;
use lilith_plugin_mail::lists::{Lists, VaultSealer};
use lilithd::wire::now_ms;

use crate::rig::{self, Rig};

/// The public form, list "news".
pub const FORM: &str = "/p/mail/lists/subscribe?list=news";
/// The guarded POST.
pub const POST: &str = "/p/mail/lists/subscribe";
/// Past the policy's `min_ms` (2 s default).
pub const HUMAN_MS: u64 = 3_000;

/// The binary's clock (installed on first use; every later boot's guard reads it).
pub fn clock() -> &'static ManualClock {
    crate::rig::clocks::anansi()
}

/// A booted product with mail enabled and list "news".
pub fn rig() -> Rig {
    clock();
    let r = rig::rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let l = Lists::new(&sealer);
    l.ensure_list(&ctx, "news", "Nocturne news", now_ms())
        .unwrap();
    drop(ctx);
    r
}

/// `method url` from TCP peer `peer`, with an optional `X-Forwarded-For`.
pub fn req(method: &str, url: &str, peer: &str, xff: Option<&str>, body: &str) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(url);
    if let Some(x) = xff {
        b = b.header("x-forwarded-for", x);
    }
    if method == "POST" {
        b = b.header("content-type", "application/x-www-form-urlencoded");
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

/// GET the form as `peer`; its hidden inputs (list, `_t`, `_n`, the empty honeypot).
pub async fn form(r: &Rig, peer: &str) -> Vec<(String, String)> {
    let (code, _, html) = r.send(req("GET", FORM, peer, None, "")).await;
    assert_eq!(code, 200, "{html}");
    let attr = |tag: &str, a: &str| {
        let key = format!("{a}=\"");
        let i = tag.find(&key)? + key.len();
        Some(tag[i..].split('"').next()?.to_string())
    };
    html.split("<input ")
        .skip(1)
        .filter_map(|t| Some((attr(t, "name")?, attr(t, "value")?)))
        .collect()
}

/// `fields` with `name` set to `value` (added when missing).
pub fn with(mut fields: Vec<(String, String)>, name: &str, value: &str) -> Vec<(String, String)> {
    fields.retain(|(k, _)| k != name);
    fields.push((name.into(), value.into()));
    fields
}

/// POST `fields` as `peer`: (status, content type, body).
pub async fn post(
    r: &Rig,
    peer: &str,
    xff: Option<&str>,
    fields: &[(String, String)],
) -> (u16, String, String) {
    let body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish();
    let (code, res, text) = r.send(req("POST", POST, peer, xff, &body)).await;
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    (code, ct, text)
}

/// `SELECT COUNT(*) ...` on the product store.
pub fn count(r: &Rig, sql: &str) -> i64 {
    let (n,): (i64,) = r.booted.state.store.read(|c| c.one(sql, [])).unwrap();
    n
}

/// Rows in each table the subscribe touches: (subscriptions, outbox, held).
pub fn rows(r: &Rig) -> (i64, i64, i64) {
    (
        count(r, "SELECT COUNT(*) FROM mail_subscriptions"),
        count(r, "SELECT COUNT(*) FROM mail_outbox"),
        count(r, "SELECT COUNT(*) FROM held_submissions"),
    )
}
