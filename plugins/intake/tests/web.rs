//! W5-07b public routes: the inquiry form (neutral 202, bot verdict decides the status,
//! throttle 429, JSON + member CSRF), free slots under the live rules, and the plugin
//! contract with the routes wired (disabled = 404, rows kept).

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;
use crate::web_rig;

use std::sync::Arc;

use lilith_anansi::Verdict;
use serde_json::{json, Value};
use web_rig::{req, send, web, MEMBER};

fn form(contact: &str) -> Value {
    json!({ "contact": contact, "need": "Nocturne studio setup", "source": "site:contact",
        "_t": "signed-time-token", "website": "" })
}

fn row(w: &web_rig::Web) -> (String, i64) {
    w.lib
        .store
        .read(|c| c.one::<(String, i64)>("SELECT status, flagged FROM intake_inquiries", []))
        .unwrap()
}

#[tokio::test]
async fn inquiry_is_202_and_a_row() {
    let w = web();
    let (code, v) = w
        .call(
            "POST",
            "/inquiry",
            None,
            false,
            Some(form("ada@nocturne.example")),
        )
        .await;
    assert_eq!((code, v), (202, json!({ "ok": true })));
    assert_eq!(row(&w), ("new".into(), 0));
    let seen = w.fake.fields.lock().unwrap().clone();
    assert!(
        seen[0].iter().any(|(k, _)| k == "_t"),
        "bot check saw the form token"
    );
}

#[tokio::test]
async fn bot_verdicts_look_the_same_outside() {
    let w = web();
    *w.fake.verdict.lock().unwrap() = Verdict::Spam;
    let (code, v) = w
        .call(
            "POST",
            "/inquiry",
            None,
            false,
            Some(form("x@spam.example")),
        )
        .await;
    assert_eq!((code, v), (202, json!({ "ok": true })));
    assert_eq!(row(&w), ("spam".into(), 1), "kept, never dropped");

    let (code, v) = w
        .call("POST", "/inquiry", None, false, Some(form("")))
        .await;
    assert_eq!(
        (code, v),
        (202, json!({ "ok": true })),
        "invalid spam still looks fine"
    );
    *w.fake.verdict.lock().unwrap() = Verdict::Ham;
    assert_eq!(
        w.call("POST", "/inquiry", None, false, Some(form("")))
            .await
            .0,
        422
    );

    *w.fake.verdict.lock().unwrap() = Verdict::Suspect;
    w.call(
        "POST",
        "/inquiry",
        None,
        false,
        Some(form("b@nocturne.example")),
    )
    .await;
    let q = "SELECT COUNT(*) FROM intake_inquiries WHERE status = 'new' AND flagged = 1";
    assert_eq!(w.count(q), 1);
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_inquiries"), 2);
}

#[tokio::test]
async fn gates_rate_json_csrf_size() {
    let w = web();
    *w.fake.budget.lock().unwrap() = 1;
    assert_eq!(
        w.call("POST", "/inquiry", None, false, Some(form("a@n.example")))
            .await
            .0,
        202
    );
    let res = tower::ServiceExt::oneshot(
        w.app.clone(),
        req("POST", "/inquiry", None, false, Some(&form("a@n.example"))),
    )
    .await
    .unwrap();
    assert_eq!(res.status().as_u16(), 429);
    assert_eq!(res.headers().get("retry-after").unwrap(), "2");
    *w.fake.budget.lock().unwrap() = 100;

    let mut plain = req("POST", "/inquiry", None, false, Some(&form("a@n.example")));
    plain.headers_mut().remove("content-type");
    assert_eq!(send(&w.app, plain).await.0, 415, "a cross-site form post");
    let code = w
        .call(
            "POST",
            "/inquiry",
            Some(MEMBER),
            false,
            Some(form("a@n.example")),
        )
        .await
        .0;
    assert_eq!(code, 403, "signed in without CSRF");
    let big = json!({ "contact": "a@n.example", "need": "n".repeat(30_000) });
    assert_eq!(
        w.call("POST", "/inquiry", None, false, Some(big)).await.0,
        413
    );
    let nested = json!({ "contact": "a@n.example", "need": { "x": 1 } });
    assert_eq!(
        w.call("POST", "/inquiry", None, false, Some(nested))
            .await
            .0,
        400
    );
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_inquiries"), 1);
}

#[test]
fn disabled_plugin_is_inert() {
    let w = web();
    let probes = ["/ping", "/slots", "/admin/inquiries"];
    let failures = contract::run(Arc::new(w.plugin.clone()), &probes);
    assert!(failures.is_empty(), "{failures:#?}");
}
