//! DS-12 request routes: the public form (typed refusals, spam looks accepted, off is
//! 404, throttled), the day grid, and the admin inbox (support reads, only the admin
//! acts, CSRF on writes) with each move audited, override included.

use crate::web_rig;

use lilith_anansi::Verdict;
use serde_json::{json, Value};
use web_rig::{local, web, Web, ADMIN, MEMBER, SUPPORT};

const ON: &str = r#"{"tz":"America/New_York","requests":{"enabled":true,"per_day":2,
  "blackouts":"2026-12-24..2026-12-26","days":"tue,wed,thu,fri,sat,sun"}}"#;

fn body(email: &str, d: i8, h: i8) -> Value {
    // Day 0 means November 22nd, inside the 48-hour lead.
    let (m, d) = if d == 0 { (11, 22) } else { (12, d) };
    json!({"email": email, "name": "Ada Nocturne", "kind": "wedding", "venue": "Nocturne Hall",
        "start_ms": local(2026, m, d, h, 0), "end_ms": local(2026, m, d, h + 3, 0),
        "price": "ignored", "nonce": "form-field"})
}

async fn post(w: &Web, b: Value) -> (u16, Value) {
    w.call("POST", "/request", None, false, Some(b)).await
}

async fn first_id(w: &Web) -> String {
    let (c, v) = w
        .call("GET", "/admin/requests", Some(SUPPORT), false, None)
        .await;
    assert_eq!(c, 200, "{v}");
    v["requests"][0]["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn public_form_refuses_with_a_reason_and_spam_looks_accepted() {
    let w = web();
    assert_eq!(
        post(&w, body("a@nocturne.example", 4, 18)).await.0,
        404,
        "off by default"
    );
    w.lib.save(ON);
    let (c, v) = post(&w, body("a@nocturne.example", 4, 18)).await;
    assert_eq!((c, v["status"].as_str()), (202, Some("new")), "{v}");
    let (c, v) = post(&w, body("b@nocturne.example", 0, 9)).await;
    assert_eq!((c, v["error"].as_str()), (422, Some("intake.too_soon")));
    let (c, v) = post(&w, body("b@nocturne.example", 25, 18)).await;
    assert_eq!((c, v["error"].as_str()), (422, Some("intake.blocked")));
    *w.fake.verdict.lock().unwrap() = Verdict::Spam;
    let (c, _) = post(&w, body("not-an-email", 25, 18)).await;
    assert_eq!(c, 202, "a bot learns nothing");
    let rows = w.lib.intake.list_requests(None, 10).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].details["venue"], "Nocturne Hall");
    assert!(
        rows[0].details.get("price").is_none(),
        "only known detail keys are kept"
    );
    *w.fake.budget.lock().unwrap() = 0;
    assert_eq!(post(&w, body("c@nocturne.example", 4, 18)).await.0, 429);
}

#[tokio::test]
async fn admin_reads_with_read_and_acts_with_manage_audited() {
    let w = web();
    w.lib.save(ON);
    assert_eq!(post(&w, body("a@nocturne.example", 4, 18)).await.0, 202);
    assert_eq!(post(&w, body("b@nocturne.example", 4, 19)).await.0, 202);
    let id = first_id(&w).await;
    let (c, _) = w
        .call("GET", "/admin/requests", Some(MEMBER), false, None)
        .await;
    assert_eq!(c, 403);
    assert_eq!(
        w.call("GET", "/admin/requests", None, false, None).await.0,
        401
    );
    let url = format!("/admin/requests/{id}/accept");
    let (c, _) = w
        .call("POST", &url, Some(SUPPORT), true, Some(json!({})))
        .await;
    assert_eq!(c, 403, "read is not manage");
    let (c, _) = w
        .call("POST", &url, Some(ADMIN), false, Some(json!({})))
        .await;
    assert_eq!(c, 403, "CSRF on writes");
    let (c, v) = w
        .call("POST", &url, Some(ADMIN), true, Some(json!({})))
        .await;
    assert_eq!((c, v["status"].as_str()), (200, Some("accepted")), "{v}");
    let (c, v) = w
        .call(
            "GET",
            "/admin/requests?status=new",
            Some(ADMIN),
            false,
            None,
        )
        .await;
    assert_eq!(c, 200);
    let other = v["requests"][0]["id"].as_str().unwrap().to_string();
    let url = format!("/admin/requests/{other}/accept");
    let (c, v) = w
        .call("POST", &url, Some(ADMIN), true, Some(json!({})))
        .await;
    assert_eq!((c, v["error"].as_str()), (409, Some("intake.taken")));
    let ok = json!({"override": true, "note": "two gigs this day, I know"});
    let (c, _) = w.call("POST", &url, Some(ADMIN), true, Some(ok)).await;
    assert_eq!(c, 200);
    let audit = w.fake.audit.lock().unwrap().clone();
    let acts: Vec<_> = audit
        .iter()
        .filter(|a| a.1 == "intake.request.accept")
        .collect();
    assert_eq!(acts.len(), 2, "both accepts audited");
    assert!(acts[1].3.contains("\"override\":true"));
    let (c, v) = w
        .call(
            "GET",
            &format!("/admin/requests/{other}"),
            Some(SUPPORT),
            false,
            None,
        )
        .await;
    assert_eq!(c, 200);
    assert_eq!(v["log"][1]["note"], "two gigs this day, I know");
    let bad = format!("/admin/requests/{other}/expire");
    assert_eq!(
        w.call("POST", &bad, Some(ADMIN), true, Some(json!({})))
            .await
            .0,
        404
    );
}
