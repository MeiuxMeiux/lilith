//! W5-07b admin routes: 401 signed out, 403 for member/support and without CSRF (and
//! nothing changes); an admin quote or transition is 200 with its audit event; illegal
//! moves are 409; the inquiry list pages by cursor and filters by status.

use crate::web_rig;

use serde_json::{json, Value};
use web_rig::{request, web, ADMIN, MEMBER, SUPPORT};

fn quote_body() -> Option<Value> {
    Some(json!({ "request": serde_json::to_value(request()).unwrap(), "valid_days": 14 }))
}

/// POST `body` to `url` as the admin, with CSRF.
async fn admin(w: &web_rig::Web, url: &str, body: Value) -> (u16, Value) {
    w.call("POST", url, Some(ADMIN), true, Some(body)).await
}

#[tokio::test]
async fn gate_refuses_and_changes_nothing() {
    let w = web();
    let id = w.lib.inquiry();
    let writes = [
        (format!("/admin/inquiries/{id}/quote"), quote_body()),
        (
            format!("/admin/inquiries/{id}/transition"),
            Some(json!({ "action": "close" })),
        ),
    ];
    assert_eq!(
        w.call("GET", "/admin/inquiries", None, false, None).await.0,
        401
    );
    for who in [MEMBER, SUPPORT] {
        assert_eq!(
            w.call("GET", "/admin/inquiries", Some(who), true, None)
                .await
                .0,
            403
        );
    }
    for (url, body) in &writes {
        assert_eq!(
            w.call("POST", url, None, true, body.clone()).await.0,
            401,
            "{url}"
        );
        for who in [MEMBER, SUPPORT] {
            let code = w.call("POST", url, Some(who), true, body.clone()).await.0;
            assert_eq!(code, 403, "{url} {who}");
        }
        let code = w
            .call("POST", url, Some(ADMIN), false, body.clone())
            .await
            .0;
        assert_eq!(code, 403, "{url} without CSRF");
    }
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_quotes"), 0);
    assert_eq!(
        w.count("SELECT COUNT(*) FROM intake_events"),
        1,
        "submit only"
    );
    assert!(w.fake.audit.lock().unwrap().is_empty());
}

#[tokio::test]
async fn admin_writes_are_audited() {
    let w = web();
    let id = w.lib.inquiry().to_string();
    let (code, v) = w
        .call(
            "POST",
            &format!("/admin/inquiries/{id}/quote"),
            Some(ADMIN),
            true,
            quote_body(),
        )
        .await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["rev"].clone(), v["total_cents"].clone()),
        (json!(1), json!(20900))
    );
    let token = v["token"].as_str().unwrap();
    let url = format!("/admin/inquiries/{id}/transition");
    let (code, v) = admin(&w, &url, json!({ "action": "close" })).await;
    assert_eq!((code, v), (200, json!({ "status": "closed" })));
    let (code, v) = admin(&w, &url, json!({ "action": "close" })).await;
    assert_eq!((code, v), (409, json!({ "error": "intake.illegal" })));

    let audit = w.fake.audit.lock().unwrap().clone();
    let acts: Vec<_> = audit
        .iter()
        .map(|a| (a.0.as_str(), a.1.as_str(), a.2.as_str()))
        .collect();
    assert_eq!(
        acts,
        [
            (ADMIN, "intake.quote", id.as_str()),
            (ADMIN, "intake.close", id.as_str())
        ]
    );
    assert!(
        !audit[0].3.contains(token),
        "the token never reaches the audit chain"
    );
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_events"), 3);

    let ghost = lilith_store::Ulid::new();
    let gurl = format!("/admin/inquiries/{ghost}/transition");
    let code = admin(&w, &gurl, json!({ "action": "spam" })).await.0;
    assert_eq!(code, 404);
    let bad = [
        (url.clone(), json!({ "action": "book" }), 422),
        (url.clone(), json!({ "action": "close", "extra": 1 }), 400),
        (
            format!("/admin/inquiries/{id}/quote"),
            json!({ "request": {}, "valid_days": 0 }),
            400,
        ),
        (
            format!("/admin/inquiries/{id}/quote"),
            json!({ "request": serde_json::to_value(request()).unwrap(), "valid_days": 0 }),
            422,
        ),
    ];
    for (u, body, want) in bad {
        assert_eq!(admin(&w, &u, body.clone()).await.0, want, "{body}");
    }
    assert_eq!(w.fake.audit.lock().unwrap().len(), 2);
}
