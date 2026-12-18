//! Helpers for `sms_wizard.rs`: Nocturne settings with a pinned account, a brand plan made
//! through the library, form posts, event counts, and the screen over the fake provider.

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use axum::middleware::from_fn_with_state;
use axum::Router;
use http_body_util::BodyExt;
use lilith_auth::session::http::{layer, SessionState};
use lilith_ledger::prices::Prices;
use lilith_plugin_sms::a2p_form::Brand;
use lilith_plugin_sms::{config_from, system_clock, A2p, A2pStep, FakeA2p};
use lilithd::sms_wizard::routes_with;
use tower::ServiceExt;

use crate::rig::{Rig, Who};
use crate::sms_kit::count;

pub const SETTINGS: &str = r#"{"account":"acct-nocturne"}"#;

pub fn settings(r: &Rig) {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             SELECT ?2, COALESCE(MAX(rev), 0) + 1, ?1, 0, 'nocturne-test'
             FROM plugin_settings_revs WHERE plugin = ?2";
    let st = &r.booted.state.store;
    st.write(|c| c.execute(q, [SETTINGS, "sms"]).map(|_| ()))
        .unwrap();
}

/// Plan the Nocturne brand through the library; its hash.
pub fn plan_brand(r: &Rig) -> String {
    let st = &r.booted.state;
    let brand = Brand {
        legal_name: "Nocturne Labs LLC".into(),
        display_name: "Nocturne".into(),
        website: "https://nocturne.example/sms".into(),
        vertical: "technology".into(),
        country: "US".into(),
    };
    let w = A2p::new(
        lilithd::wire::sms::walled(&st.store),
        None,
        st.ledger.clone(),
        config_from(Some(SETTINGS)),
        Prices::builtin(),
        system_clock(),
    );
    w.plan(A2pStep::Brand, &brand, None, "nocturne-test")
        .unwrap()
        .hash
}

pub fn form(url: &str, w: &Who, csrf: &str, hash: &str) -> Request<Body> {
    Request::post(url)
        .header("cookie", w.cookie())
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(format!("csrf={csrf}&plan_hash={hash}")))
        .unwrap()
}

pub fn events(r: &Rig, ev: &str) -> i64 {
    let q = format!("SELECT COUNT(*) FROM sms_a2p_events WHERE event = '{ev}'");
    count(r, &q)
}

/// The screen over `fake`, behind the session layer (the live app wires no provider).
pub fn fake_app(r: &Rig, fake: Arc<FakeA2p>) -> Router {
    let st = &r.booted.state;
    let sess = SessionState {
        store: st.store.clone(),
        sessions: st.sessions.clone(),
    };
    routes_with(st.clone(), Some(fake)).layer(from_fn_with_state(sess, layer))
}

/// `req` on `app`: status and body text.
pub async fn send(app: &Router, req: Request<Body>) -> (u16, String) {
    let res = app.clone().oneshot(req).await.unwrap();
    let code = res.status().as_u16();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, String::from_utf8_lossy(&bytes).to_string())
}
