//! DD-42 live nav badge: `GET /admin/badge/new` counts inquiries and booking requests
//! still in `new` (the shell shows it on the Booking entry); intake.read or manage, else 403.

use crate::web_rig;

use serde_json::json;
use web_rig::{web, ADMIN, MEMBER, SUPPORT};

#[tokio::test]
async fn new_badge_counts_new_inquiries_for_readers_only() {
    let w = web();
    let (code, v) = w
        .call("GET", "/admin/badge/new", Some(ADMIN), false, None)
        .await;
    assert_eq!((code, v), (200, json!({ "count": 0 })));
    let a = w.lib.inquiry();
    w.lib.inquiry();
    w.lib
        .intake
        .act(a, lilith_plugin_intake::Action::MarkSpam)
        .unwrap();
    let (code, v) = w
        .call("GET", "/admin/badge/new", Some(SUPPORT), false, None)
        .await;
    assert_eq!(
        (code, v["count"].clone()),
        (200, json!(1)),
        "spam is not new"
    );
    let (code, _) = w
        .call("GET", "/admin/badge/new", Some(MEMBER), false, None)
        .await;
    assert_eq!(code, 403);
    let (code, _) = w.call("GET", "/admin/badge/new", None, false, None).await;
    assert_eq!(code, 401);
    let (code, _) = w
        .call("GET", "/admin/badge/nope", Some(ADMIN), false, None)
        .await;
    assert_eq!(code, 404);
}
