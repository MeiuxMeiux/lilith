//! Flag, queue (no-store), approve/hide (204, one audit row each, row kept), ban with
//! expiry honoured, unban/shadow/unshadow; the chain verifies.

use axum::http::StatusCode;
use serde_json::{json, Value};

use super::common::moderation::MO;
use super::common::{new, text, ADA, BO};
use super::{call, setup};

#[test]
fn moderator_actions_are_204_audited_and_keep_rows() {
    let (r, p, id) = setup("modweb-act");
    let flag = json!({ "comment": id, "reason": "spam", "note": "Nocturne ad" });
    assert_eq!(
        call(&p, "POST", "/c/docs/flag", None, true, &flag).code,
        401
    );
    assert_eq!(
        call(&p, "POST", "/c/docs/flag", Some(BO), false, &flag).code,
        403
    );
    let worse = json!({ "comment": id, "reason": "rude", "note": "" });
    assert_eq!(
        call(&p, "POST", "/c/docs/flag", Some(BO), true, &worse).code,
        422
    );
    assert_eq!(
        call(&p, "POST", "/c/blog/flag", Some(BO), true, &flag).code,
        404
    );
    assert_eq!(
        call(&p, "POST", "/c/docs/flag", Some(BO), true, &flag).code,
        204
    );
    let q = call(&p, "GET", "/mod/queue", Some(MO), false, &Value::Null);
    assert_eq!((q.code, q.cache.as_str()), (StatusCode::OK, "no-store"));
    assert_eq!(q.body["items"][0]["comment"], json!(id));
    assert_eq!(q.body["items"][0]["reasons"], json!(["spam"]));
    assert_eq!(q.body["items"][0]["excerpt"], json!("a Nocturne note"));
    let why = json!({ "reason": "advert" });
    let mut n = 0;
    for a in ["hide", "approve", "hide"] {
        let u = format!("/mod/comments/{id}/{a}");
        let o = call(&p, "POST", &u, Some(MO), true, &why);
        assert_eq!(
            (o.code, o.cache.as_str()),
            (StatusCode::NO_CONTENT, "no-store"),
            "{a}"
        );
        n += 1;
        assert_eq!(r.audit_rows(), n, "{a} appended one audit row");
    }
    let t = r.c.thread("docs").unwrap();
    assert_eq!(t.comments.len(), 1, "hide keeps the row");
    assert!(t.comments[0].hidden);
    let q = call(&p, "GET", "/mod/queue", Some(MO), false, &Value::Null);
    assert_eq!(q.body["items"], json!([]), "flags resolved");

    let until = r.clock.now() + 60_000;
    let ban = json!({ "reason": "spam run", "until": until });
    let u = format!("/mod/members/{BO}/ban");
    assert_eq!(call(&p, "POST", &u, Some(MO), true, &ban).code, 204);
    assert!(
        r.c.post(&new("docs", None, BO, text("again"))).is_err(),
        "banned"
    );
    r.clock.advance(60_000);
    r.c.post(&new("docs", None, BO, text("back")))
        .expect("ban expired");
    for a in ["unban", "shadow", "unshadow"] {
        let u = format!("/mod/members/{ADA}/{a}");
        assert_eq!(call(&p, "POST", &u, Some(MO), true, &why).code, 204, "{a}");
    }
    assert_eq!(r.audit_rows(), n + 4);
    assert!(r.audit_ok());
}
