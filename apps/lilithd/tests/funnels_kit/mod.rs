//! Funnels rig: mail on with list `launch`, funnels on, and the fixture funnel written
//! through the plugin's own book (no seal needed for steps and words): landing, capture
//! (A 75 / B 25), thank-you. Requests carry a TCP peer for the guard.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilith_plugin_funnels::{Book, Copy, Sealer, StepKind, VariantState};
use lilith_plugin_mail::lists::{Lists, VaultSealer};
use lilith_store::{AuditSink, PluginStore};
use lilithd::wire::now_ms;

use crate::rig::{self, Rig};

/// Steps and words never seal; leads go through the real vault over HTTP.
struct NoSeal;
impl Sealer for NoSeal {
    fn seal(&self, _: &[u8]) -> Result<Vec<u8>, String> {
        Err("not in the fixture".into())
    }
    fn open(&self, _: &[u8]) -> Result<Vec<u8>, String> {
        Err("not in the fixture".into())
    }
    fn mac(&self, _: &str, _: &[u8]) -> Result<[u8; 32], String> {
        Err("not in the fixture".into())
    }
}

pub const PEER: &str = "203.0.113.40";

/// (rig, capture variants A and B).
pub fn site() -> (Rig, String, String) {
    crate::rig::clocks::funnels();
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    p.enable("mail").unwrap();
    p.enable("funnels").unwrap();
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let l = Lists::new(&sealer);
    l.ensure_list(&ctx, "launch", "Nocturne launch", now_ms())
        .unwrap();
    drop(ctx);
    let sink: AuditSink =
        Arc::new(|c, e| lilithd::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let store = PluginStore::new(r.booted.state.store.clone(), "funnels_").unwrap();
    let store = store.with_audit(sink);
    let b = Book::new(store, Arc::new(NoSeal), Arc::new(now_ms));
    let a = "nocturne-admin";
    let f = b.create_funnel(a, "launch", "Nocturne launch").unwrap();
    let live = |kind, label: &str, weight, head: &str| {
        let s = b.add_step(a, &f, kind).unwrap();
        let v = b.add_variant(a, &s, label, weight).unwrap();
        b.set_state(a, &v, VariantState::Live).unwrap();
        let words = Copy {
            headline: head.into(),
            text: "Nocturne, at night.".into(),
            ..Copy::default()
        };
        b.set_copy(a, &v, &words).unwrap();
        (s, v)
    };
    live(StepKind::Landing, "Landing", 100, "Meet Nocturne");
    let (cap, va) = live(StepKind::Capture, "A", 75, "Join A");
    let vb = b.add_variant(a, &cap, "B", 25).unwrap();
    b.set_state(a, &vb, VariantState::Live).unwrap();
    b.set_copy(
        a,
        &vb,
        &Copy {
            headline: "Join B".into(),
            ..Copy::default()
        },
    )
    .unwrap();
    live(StepKind::ThankYou, "Thanks", 100, "Thank you");
    (r, va, vb)
}

/// `method url` from [`PEER`] with extra headers.
pub fn req(method: &str, url: &str, head: &[(&str, &str)], body: &str) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(url);
    if method == "POST" {
        b = b.header("content-type", "application/x-www-form-urlencoded");
    }
    for (k, v) in head {
        b = b.header(*k, *v);
    }
    let mut req = b.body(Body::from(body.to_owned())).unwrap();
    let addr: SocketAddr = format!("{PEER}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

/// The hidden inputs of a capture page.
pub fn hidden(html: &str) -> Vec<(String, String)> {
    let attr = |tag: &str, a: &str| {
        let key = format!("{a}=\"");
        let i = tag.find(&key)? + key.len();
        Some(tag[i..].split('"').next()?.to_string())
    };
    html.split("<input type=\"hidden\" ")
        .skip(1)
        .filter_map(|t| Some((attr(t, "name")?, attr(t, "value")?)))
        .collect()
}

/// `SELECT COUNT(*) ...` on the product store.
pub fn count(r: &Rig, sql: &str) -> i64 {
    let (n,): (i64,) = r.booted.state.store.read(|c| c.one(sql, [])).unwrap();
    n
}

/// The capture form body: hidden fields plus `email`.
pub fn form(fields: &[(String, String)], email: &str) -> String {
    let mut f = form_urlencoded::Serializer::new(String::new());
    f.extend_pairs(fields.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    f.append_pair("email", email).finish()
}
