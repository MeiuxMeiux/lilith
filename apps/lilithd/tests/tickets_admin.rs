//! W7-05b staff API on the booted app: perms live per route (member 403, support views but
//! cannot triage), 409 bad_transition, internal comments only on the staff detail, shots
//! served no-store + nosniff, hide = wontfix + hidden with the row kept, writes audited.
#![cfg(feature = "tickets")]

use crate::rig;
use crate::tickets_kit;

use serde_json::{json, Value};
use tickets_kit::{anon, id_of, report, rig, user, with, PNG};

/// `method url` as `who` with CSRF and an optional JSON body: (status, JSON or Null).
async fn call(
    r: &rig::Rig,
    m: &str,
    url: &str,
    who: &rig::Who,
    body: Option<Value>,
) -> (u16, Value) {
    let text = body.map(|b| b.to_string());
    let (code, _, out) = r.call(m, url, Some(who), true, text.as_deref()).await;
    (code, serde_json::from_str(&out).unwrap_or(Value::Null))
}

/// One anonymous ticket with a screenshot; returns its id.
async fn filed(r: &rig::Rig, staff: &rig::Who) -> String {
    let (code, v) = anon(r, with(report("bug"), "shot", PNG)).await;
    assert_eq!(code, 201, "{v}");
    id_of(r, staff, &v["number"]).await
}

#[tokio::test]
async fn perms_per_route_member_403_support_views_moderator_triages() {
    let (r, owner) = rig();
    let id = filed(&r, &owner).await;
    let (member, support) = (user(&r, &owner, "member"), user(&r, &owner, "support"));
    let one = format!("/admin/api/tickets/{id}");
    for url in ["/admin/api/tickets".to_string(), one.clone()] {
        assert_eq!(call(&r, "GET", &url, &member, None).await.0, 403, "{url}");
        assert_eq!(call(&r, "GET", &url, &support, None).await.0, 200, "{url}");
    }
    let to = Some(json!({ "to": "triaged" }));
    let url = format!("{one}/status");
    assert_eq!(call(&r, "POST", &url, &support, to.clone()).await.0, 403);
    assert_eq!(call(&r, "POST", &url, &member, to.clone()).await.0, 403);
    let moderator = user(&r, &owner, "moderator");
    let (code, v) = call(&r, "POST", &url, &moderator, to).await;
    assert_eq!(code, 200, "{v}");
    let (code, _, _) = r.call("GET", "/admin/api/tickets", None, false, None).await;
    assert_eq!(code, 401, "signed out");
}

#[tokio::test]
async fn bad_transition_is_409_and_writes_need_csrf() {
    let (r, owner) = rig();
    let id = filed(&r, &owner).await;
    let url = format!("/admin/api/tickets/{id}/status");
    let (code, v) = call(&r, "POST", &url, &owner, Some(json!({ "to": "new" }))).await;
    assert_eq!(
        (code, v["error"].clone()),
        (409, json!("bad_transition")),
        "{v}"
    );
    let body = json!({ "to": "resolved" }).to_string();
    let (code, _, _) = r.call("POST", &url, Some(&owner), false, Some(&body)).await;
    assert_eq!(code, 403, "no CSRF header");
    let (code, v) = call(&r, "POST", &url, &owner, Some(json!({ "to": "resolved" }))).await;
    assert_eq!(code, 200, "{v}");
    let (code, v) = call(
        &r,
        "POST",
        &url,
        &owner,
        Some(json!({ "to": "in_progress" })),
    )
    .await;
    assert_eq!(
        (code, v["error"].clone()),
        (409, json!("bad_transition")),
        "{v}"
    );
}

#[tokio::test]
async fn internal_comments_stay_on_the_staff_side() {
    let (r, owner) = rig();
    let id = filed(&r, &owner).await;
    let url = format!("/admin/api/tickets/{id}/comments");
    let secret = "Nocturne staff only: suspect cache";
    let note = json!({ "body": secret, "internal": true });
    assert_eq!(call(&r, "POST", &url, &owner, Some(note)).await.0, 200);
    let (_, v) = call(&r, "GET", &format!("/admin/api/tickets/{id}"), &owner, None).await;
    assert_eq!(v["comments"][0]["internal"], json!(true), "{v}");
    // Reporter-facing replies (the form and its answer) never carry comment text.
    let (_, _, form) = r.call("GET", "/p/tickets/new", None, false, None).await;
    let (code, reply) = anon(&r, report("question")).await;
    assert_eq!(code, 201, "{reply}");
    for body in [form, reply.to_string()] {
        assert!(!body.contains(secret), "leaked: {body}");
    }
    let m = user(&r, &owner, "member");
    let (code, v) = call(&r, "GET", &format!("/admin/api/tickets/{id}"), &m, None).await;
    assert!(code == 403 && !v.to_string().contains(secret), "{v}");
}

#[tokio::test]
async fn shot_is_served_no_store_nosniff_with_its_type() {
    let (r, owner) = rig();
    let id = filed(&r, &owner).await;
    let (_, v) = call(&r, "GET", &format!("/admin/api/tickets/{id}"), &owner, None).await;
    let shot = v["shots"][0]["id"].as_str().expect("one shot").to_string();
    let url = format!("/admin/api/tickets/{id}/shots/{shot}");
    let (code, res, body) = r.call("GET", &url, Some(&owner), false, None).await;
    assert_eq!(code, 200);
    let h = |k: &str| {
        res.headers()
            .get(k)
            .map(|v| v.to_str().unwrap().to_string())
    };
    assert_eq!(h("x-content-type-options").as_deref(), Some("nosniff"));
    assert_eq!(h("cache-control").as_deref(), Some("no-store"));
    assert_eq!(h("content-type").as_deref(), Some("image/png"));
    assert!(body.as_bytes().starts_with(b"\x89PNG") || body.starts_with('\u{fffd}'));
    let m = user(&r, &owner, "member");
    assert_eq!(r.call("GET", &url, Some(&m), false, None).await.0, 403);
}

#[tokio::test]
async fn hide_is_wontfix_hidden_and_keeps_the_row() {
    let (r, owner) = rig();
    let id = filed(&r, &owner).await;
    let url = format!("/admin/api/tickets/{id}/hide");
    let (code, v) = call(&r, "POST", &url, &owner, None).await;
    assert_eq!(code, 200, "{v}");
    let (code, v) = call(&r, "GET", &format!("/admin/api/tickets/{id}"), &owner, None).await;
    assert_eq!(code, 200, "row kept: {v}");
    assert_eq!(
        (v["ticket"]["status"].clone(), v["ticket"]["hidden"].clone()),
        (json!("wontfix"), json!(true))
    );
    let st = &r.booted.state.store;
    let q = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'ticket.%'";
    let n = st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0;
    assert!(n >= 1, "hide audited");
}
