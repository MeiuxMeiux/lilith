//! W5-01b admin routes: 401 without a session, 403 without `pricing.edit` or (on PUT)
//! without CSRF; a bad book is 422 with its typed code and no row; good PUTs append
//! revisions (never edit), are audited, and the history lists them newest first.
use crate::common;

use common::{doc, rig};
use serde_json::{json, Value};

const ADMIN: Option<(&str, bool)> = Some(("nocturne-admin", true));

#[tokio::test]
async fn admin_needs_session_perm_and_csrf() {
    let r = rig(1);
    let body = doc().to_string();
    let put = |w| r.call("PUT", "/admin/book", w, &body);
    assert_eq!(put(None).await.0, 401);
    assert_eq!(put(Some(("nocturne-member", true))).await.0, 403, "no perm");
    assert_eq!(put(Some(("nocturne-admin", false))).await.0, 403, "no CSRF");
    assert_eq!(r.call("GET", "/admin/book", None, "").await.0, 401);
    let member = Some(("nocturne-member", true));
    assert_eq!(
        r.call("GET", "/admin/book/revisions", member, "").await.0,
        403
    );
    assert_eq!(r.rows(), 0);
    assert!(r.audit.lock().unwrap().is_empty());
}

#[tokio::test]
async fn bad_book_is_422_and_writes_nothing() {
    let r = rig(1);
    let mut d = doc();
    d["book"]["items"][0]["unit_cents"] = json!(-1);
    let (code, _, text) = r.call("PUT", "/admin/book", ADMIN, &d.to_string()).await;
    assert_eq!(code, 422);
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["error"],
        "pricing.negative"
    );
    let mut d = doc();
    d["expires"] = json!({ "GHOST": 1 });
    let (code, _, text) = r.call("PUT", "/admin/book", ADMIN, &d.to_string()).await;
    assert_eq!((code, text.contains("pricing.unknown_coupon")), (422, true));
    let (code, _, text) = r.call("PUT", "/admin/book", ADMIN, "{\"book\":1}").await;
    assert_eq!((code, text.contains("pricing.decode")), (422, true));
    assert_eq!(r.rows(), 0);
    assert!(r.audit.lock().unwrap().is_empty());
}

#[tokio::test]
async fn revisions_append_and_are_audited() {
    let r = rig(1);
    let first = doc();
    let mut second = doc();
    second["book"]["items"][3]["unit_cents"] = json!(950);
    for (n, d) in [(1, &first), (2, &second)] {
        let (code, _, text) = r.call("PUT", "/admin/book", ADMIN, &d.to_string()).await;
        assert_eq!(code, 200, "{text}");
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["revision"]["version"], json!(n));
    }
    assert_eq!(r.rows(), 2);
    let (code, _, text) = r.call("GET", "/admin/book", ADMIN, "").await;
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!((code, v["revision"].clone()), (200, json!(2)));
    assert_eq!(v["doc"]["book"]["items"][3]["unit_cents"], json!(950));
    assert_eq!(v["doc"]["policy"]["coupons"][0]["code"], json!("NIGHT10"));
    let (_, _, text) = r.call("GET", "/admin/book/revisions", ADMIN, "").await;
    let v: Value = serde_json::from_str(&text).unwrap();
    let versions: Vec<i64> = v["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions, vec![2, 1]);
    assert!(!text.contains("NIGHT10"), "history carries metadata only");
    let log = r.audit.lock().unwrap().clone();
    assert_eq!(log.len(), 2);
    assert!(log
        .iter()
        .all(|l| l.starts_with("nocturne-admin pricing.book.put ")));
    let edit = r
        .store
        .write(|c| c.execute("UPDATE pricing_books SET author = 'x'", []));
    assert!(edit.is_err(), "rows are append-only");
}
