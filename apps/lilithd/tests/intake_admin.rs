//! W5-07c admin routes on the live app: `intake.manage` is read live from RBAC (member
//! and support 403), writes need CSRF (403 without), and an admin's quote and transition
//! answer 200 with one kernel audit row each, in the same transaction; the chain verifies.
#![cfg(feature = "intake")]

mod intake_kit;
use crate::rig;

use intake_kit::{count, inquire, member, newest, quote_body, ready};
use lilith_kernel::audit::{verify, Verdict};
use rig::parse;
use serde_json::json;

const AUDITED: &str = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'intake.%'";

#[tokio::test]
async fn admin_writes_need_manage_and_csrf_and_land_on_the_chain() {
    let (r, owner) = ready().await;
    assert_eq!(inquire(&r, "Nocturne licence and setup").await, 202);
    let id = newest(&r).0;
    let (quote, moved) = (
        format!("/p/intake/admin/inquiries/{id}/quote"),
        format!("/p/intake/admin/inquiries/{id}/transition"),
    );
    let close = json!({ "action": "close" }).to_string();
    let list = "/p/intake/admin/inquiries";

    let ada = member(&r, &owner, "Nocturne Ada", "member");
    let sam = member(&r, &owner, "Nocturne Sam", "support");
    let eve = member(&r, &owner, "Nocturne Eve", "admin");
    assert_eq!(r.call("GET", list, None, false, None).await.0, 401);
    for who in [&ada, &sam] {
        assert_eq!(r.call("GET", list, Some(who), false, None).await.0, 403);
        let b = quote_body();
        let (code, _, _) = r.call("POST", &quote, Some(who), true, Some(&b)).await;
        assert_eq!(code, 403, "no intake.manage");
        let (code, _, _) = r.call("POST", &moved, Some(who), true, Some(&close)).await;
        assert_eq!(code, 403, "no intake.manage");
    }
    let b = quote_body();
    let (code, _, _) = r.call("POST", &quote, Some(&eve), false, Some(&b)).await;
    assert_eq!(code, 403, "no CSRF");
    let (code, _, _) = r
        .call("POST", &moved, Some(&eve), false, Some(&close))
        .await;
    assert_eq!(code, 403, "no CSRF");
    assert_eq!(count(&r, AUDITED), 0);
    assert_eq!(newest(&r).1, "new", "nothing moved");

    let (code, _, text) = r.call("GET", list, Some(&eve), false, None).await;
    assert_eq!(code, 200, "{text}");
    let (code, _, text) = r.call("POST", &quote, Some(&eve), true, Some(&b)).await;
    assert_eq!(code, 200, "{text}");
    let q = parse(&text);
    assert!(
        q["total_cents"].as_i64().unwrap() > 0 && q["token"].is_string(),
        "{q}"
    );
    assert_eq!(count(&r, AUDITED), 1, "quote audited");
    let (code, _, text) = r.call("POST", &moved, Some(&eve), true, Some(&close)).await;
    assert_eq!((code, parse(&text)), (200, json!({ "status": "closed" })));
    assert_eq!(count(&r, AUDITED), 2, "transition audited");
    let row = "SELECT COUNT(*) FROM audit_log WHERE action = 'intake.close' AND json_valid(data)";
    assert_eq!(count(&r, row), 1, "audit data is JSON");

    let v = verify(&r.booted.state.store).unwrap();
    assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
}
