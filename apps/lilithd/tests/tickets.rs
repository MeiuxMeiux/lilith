//! W7-05b gating: with `--features tickets` but the plugin disabled, both trees answer 404
//! (`/p/tickets/*` by the kernel gate, `/admin/api/tickets*` with `tickets_off`); without
//! the feature the staff paths still route (other methods 405) and every one is 404.

use crate::rig;

const STAFF: [(&str, &str, &str); 6] = [
    ("GET", "/admin/api/tickets", ""),
    ("GET", "/admin/api/tickets/nocturne", ""),
    ("GET", "/admin/api/tickets/nocturne/shots/nocturne", ""),
    (
        "POST",
        "/admin/api/tickets/nocturne/status",
        r#"{"to":"triaged"}"#,
    ),
    (
        "POST",
        "/admin/api/tickets/nocturne/comments",
        r#"{"body":"Nocturne"}"#,
    ),
    ("POST", "/admin/api/tickets/nocturne/hide", ""),
];

#[tokio::test]
async fn off_or_disabled_answers_404_on_both_trees() {
    let r = rig::rig();
    let owner = r.owner();
    for (m, url, json) in STAFF {
        let json = Some(json).filter(|j| !j.is_empty());
        let (code, _, body) = r.call(m, url, Some(&owner), true, json).await;
        assert_eq!(code, 404, "{m} {url}: {body}");
        assert!(body.contains("tickets_off"), "{m} {url}: {body}");
    }
    for m in ["GET", "POST"] {
        let (code, _, body) = r.call(m, "/p/tickets/new", None, false, None).await;
        assert_eq!(code, 404, "{m} /p/tickets/new: {body}");
    }
    let (code, _, _) = r
        .call("DELETE", "/admin/api/tickets", Some(&owner), true, None)
        .await;
    assert_eq!(code, 405, "the path routes; no delete anywhere");
}
