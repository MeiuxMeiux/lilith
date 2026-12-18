//! 401 signed out, 403 member or missing CSRF, 403 rules PUT without the admin perm,
//! 422 bad reason, 404 unknown action; nothing refused reaches the audit chain.

use serde_json::{json, Value};

use super::common::moderation::MO;
use super::common::BO;
use super::{call, setup, BOSS};

#[test]
fn gate_statuses_on_every_route() {
    let (r, p, id) = setup("modweb-gate");
    let why = json!({ "reason": "x" });
    let posts = [
        format!("/mod/comments/{id}/approve"),
        format!("/mod/comments/{id}/hide"),
        format!("/mod/members/{BO}/ban"),
        format!("/mod/members/{BO}/unban"),
        format!("/mod/members/{BO}/shadow"),
        format!("/mod/members/{BO}/unshadow"),
    ];
    for u in &posts {
        assert_eq!(call(&p, "POST", u, None, true, &why).code, 401, "{u}");
        assert_eq!(call(&p, "POST", u, Some(BO), true, &why).code, 403, "{u}");
        assert_eq!(call(&p, "POST", u, Some(MO), false, &why).code, 403, "{u}");
    }
    for u in ["/mod/queue", "/mod/rules"] {
        assert_eq!(call(&p, "GET", u, None, false, &Value::Null).code, 401);
        assert_eq!(call(&p, "GET", u, Some(BO), false, &Value::Null).code, 403);
    }
    let rules = json!({ "new_days": 0, "links": false, "max_mentions": 9 });
    assert_eq!(
        call(&p, "PUT", "/mod/rules", Some(BO), true, &rules).code,
        403
    );
    assert_eq!(
        call(&p, "PUT", "/mod/rules", Some(MO), true, &rules).code,
        403,
        "not admin"
    );
    assert_eq!(
        call(&p, "PUT", "/mod/rules", Some(BOSS), false, &rules).code,
        403
    );
    assert_eq!(r.audit_rows(), 0, "nothing refused was audited");
    let bad = json!({ "reason": "  " });
    let u = format!("/mod/comments/{id}/hide");
    assert_eq!(call(&p, "POST", &u, Some(MO), true, &bad).code, 422);
    let ghost = "/mod/comments/nope/frob";
    assert_eq!(call(&p, "POST", ghost, Some(MO), true, &why).code, 404);
}
