//! OSS-RELEASE §3: a default install makes no outbound call. A fresh boot (default
//! plugins, no keys) runs the per-minute plugin tick and the member scrub, then every
//! public route is fetched signed out and every GET as the owner; the one shared egress
//! client must not have been asked to send anything. With every compiled plugin on and
//! still no keys, the same holds: nothing calls out until an owner configures it.
//! (The Dantalion archive fetch builds its own client per call, only once an owner sets
//! `archive_base`; empty by default, so a default install never reaches it.)

use axum::body::Body;
use axum::http::Request;
use lilithd::perms::{table, Need};

use crate::rig;

fn sample(path: &str) -> String {
    let seg = |s: &str| match s.starts_with('{') {
        true => "nocturne".to_string(),
        false => s.to_string(),
    };
    path.split('/').map(seg).collect::<Vec<_>>().join("/")
}

/// Ticks, then public routes signed out, then every GET as the owner; returns sends asked.
async fn exercise(r: &rig::Rig) -> u64 {
    let st = &r.booted.state;
    let q = lilithd::wire::queue(&st.store);
    let now = lilithd::wire::now_ms();
    for minute in 0..3 {
        lilithd::wire::tick(&st.plugins, &q, now + minute * 60_000).unwrap();
    }
    lilithd::wire::members::jobs::tick(st).unwrap();
    let rows = table();
    for (m, p, need) in &rows {
        if matches!(need, Need::Public(_)) {
            let req = Request::builder().method(m.as_str()).uri(sample(p));
            r.send(req.body(Body::empty()).unwrap()).await;
        }
    }
    let o = r.step_up(&r.owner());
    for (m, p, _) in rows.iter().filter(|(m, _, _)| m == "GET") {
        r.call(m, &sample(p), Some(&o), false, None).await;
    }
    r.booted.egress.asked()
}

#[tokio::test]
async fn default_install_asks_egress_for_nothing() {
    let r = rig::rig();
    assert_eq!(exercise(&r).await, 0, "a default install called out");
}

#[tokio::test]
async fn every_plugin_on_without_keys_asks_egress_for_nothing() {
    let r = rig::with_book(rig::BOOK);
    r.enable_all();
    assert_eq!(exercise(&r).await, 0, "a keyless plugin called out");
}
