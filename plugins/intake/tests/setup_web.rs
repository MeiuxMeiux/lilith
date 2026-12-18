//! BK-09 setup routes: the admin reads the sentence, alternatives and zone; one tap
//! switches (CSRF, manage only, audited) and undo puts the previous setup back.

use crate::web_rig;

use serde_json::{json, Value};
use web_rig::{web, Web, ADMIN, MEMBER, SUPPORT};

const URL: &str = "/admin/booking/setup";

async fn tap(w: &Web, to: &str, csrf: bool) -> (u16, Value) {
    w.call("POST", URL, Some(ADMIN), csrf, Some(json!({ "to": to })))
        .await
}

fn audits(w: &Web) -> Vec<(String, String)> {
    let a = w.fake.audit.lock().unwrap();
    a.iter()
        .filter(|e| e.1.starts_with("intake.setup."))
        .map(|e| (e.1.clone(), e.3.clone()))
        .collect()
}

#[tokio::test]
async fn admin_reads_switches_and_undoes_with_an_audit_row_each() {
    let w = web();
    let (c, v) = w.call("GET", URL, Some(ADMIN), false, None).await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["current"]["id"], "request-confirm");
    assert_eq!(v["current"]["mode"], "request");
    assert!(v["current"]["sentence"]
        .as_str()
        .unwrap()
        .starts_with("People ask"));
    assert_eq!(v["alternatives"].as_array().unwrap().len(), 3);
    assert_eq!(
        v["alternatives"][0]["why"].as_str().map(str::is_empty),
        Some(false)
    );
    assert_eq!(
        (
            v["can_undo"].as_bool(),
            v["history"].as_array().map(Vec::len)
        ),
        (Some(false), Some(0))
    );
    assert!(v["zone"].as_str().is_some_and(|z| !z.is_empty()));

    let (c, v) = tap(&w, "group-party", true).await;
    assert_eq!(
        (c, v["current"]["id"].as_str()),
        (200, Some("group-party")),
        "{v}"
    );
    let (c, v) = w.call("GET", URL, Some(ADMIN), false, None).await;
    assert_eq!(
        (c, v["history"][0]["title"].as_str()),
        (200, Some("Group bookings"))
    );
    assert!(
        v["history"][0].get("rules").is_none(),
        "stored rules stay off the wire"
    );
    let (c, v) = w
        .call("POST", &format!("{URL}/undo"), Some(ADMIN), true, None)
        .await;
    assert_eq!(
        (c, v["current"]["id"].as_str()),
        (200, Some("request-confirm")),
        "{v}"
    );
    assert_eq!(
        audits(&w),
        [
            (
                "intake.setup.switch".into(),
                r#"{"preset":"group-party"}"#.into()
            ),
            (
                "intake.setup.undo".into(),
                r#"{"preset":"request-confirm"}"#.into()
            ),
        ]
    );
}

#[tokio::test]
async fn refusals_are_typed_and_leave_no_row() {
    let w = web();
    let (c, v) = tap(&w, "rental-days", true).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (422, Some("intake.invalid")),
        "not listed"
    );
    assert_eq!(tap(&w, "group-party", false).await.0, 403, "CSRF");
    let (c, _) = w
        .call(
            "POST",
            URL,
            Some(ADMIN),
            true,
            Some(json!({"to": "group-party", "x": 1})),
        )
        .await;
    assert_eq!(c, 400, "strict body");
    let (c, v) = w
        .call("POST", &format!("{URL}/undo"), Some(ADMIN), true, None)
        .await;
    assert_eq!(
        (c, v["error"].as_str()),
        (422, Some("intake.invalid")),
        "nothing to undo"
    );
    for who in [SUPPORT, MEMBER] {
        assert_eq!(
            w.call("GET", URL, Some(who), false, None).await.0,
            403,
            "{who}"
        );
        let b = Some(json!({"to": "group-party"}));
        assert_eq!(
            w.call("POST", URL, Some(who), true, b).await.0,
            403,
            "{who}"
        );
    }
    assert_eq!(w.call("GET", URL, None, false, None).await.0, 401);
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_setup"), 0);
    assert!(audits(&w).is_empty());
}
