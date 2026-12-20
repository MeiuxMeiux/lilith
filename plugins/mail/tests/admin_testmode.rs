//! L1-07: owner-only mail test mode through the admin runner (`/admin/test-mode`).

use crate::common;

use common::admin::{admin_of, run, user, FakeGate};
use common::{block_on, Fx, MemSealer, NOW};
use mail::admin::{Op, Who};
use mail::send::testmode::{self, PERM};
use serde_json::{json, Value};

fn log_rows(fx: &Fx) -> Vec<(String, String)> {
    let q = "SELECT actor, key FROM mail_settings_log ORDER BY id";
    fx.store.read(|c| c.all::<(String, String)>(q, [])).unwrap()
}

#[test]
fn owner_turns_it_on_with_an_allowlist_and_reads_it_back() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let (a, g) = (admin_of(&s), user(&[PERM], false));
    let off = run(&fx, &a, &g, Op::TestMode, false, Value::Null);
    assert_eq!(off.status, 200, "{:?}", off.body);
    assert_eq!(off.body, json!({ "on": false, "allow": [] }));
    let body = json!({ "on": true, "allow": [" Me@Example.org ", "me@example.org"] });
    let set = run(&fx, &a, &g, Op::TestModeSet, true, body);
    assert_eq!(set.status, 200, "{:?}", set.body);
    assert_eq!(set.body, json!({ "on": true, "allow": ["me@example.org"] }));
    let st = testmode::state(&fx.ctx()).unwrap();
    assert!(st.holds("guest@example.org") && !st.holds("ME@example.org"));
    let rows = log_rows(&fx);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|(actor, _)| actor == "u-admin"));
    // `on` alone leaves the allowlist as it is.
    let off = run(&fx, &a, &g, Op::TestModeSet, true, json!({ "on": false }));
    assert_eq!(
        off.body,
        json!({ "on": false, "allow": ["me@example.org"] })
    );
    assert_eq!(log_rows(&fx).len(), 3);
}

#[test]
fn refuses_without_csrf_perm_or_a_human_and_writes_nothing() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let a = admin_of(&s);
    let on = || json!({ "on": true });
    let owner = user(&[PERM], false);
    let r = run(&fx, &a, &owner, Op::TestModeSet, false, on());
    assert_eq!((r.status, r.body["error"].clone()), (403, json!("csrf")));
    let staff = user(&[mail::admin::PERM_VIEW, mail::admin::PERM_SEND], false);
    let r = run(&fx, &a, &staff, Op::TestModeSet, true, on());
    assert_eq!(
        (r.status, r.body["error"].clone()),
        (403, json!("permission"))
    );
    assert_eq!(
        run(&fx, &a, &staff, Op::TestMode, false, Value::Null).status,
        403
    );
    let agent = FakeGate {
        who: Who::Agent { id: "bot".into() },
        ..user(&[PERM], false)
    };
    for op in [Op::TestMode, Op::TestModeSet] {
        let r = run(&fx, &a, &agent, op, true, on());
        assert_eq!(
            (r.status, r.body["error"].clone()),
            (403, json!("users_only"))
        );
    }
    assert!(!testmode::state(&fx.ctx()).unwrap().on);
    assert!(log_rows(&fx).is_empty());
}

#[test]
fn bad_bodies_are_refused_before_any_write() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let (a, g) = (admin_of(&s), user(&[PERM], false));
    for (body, code) in [
        (Value::Null, "bad_json"),
        (json!({}), "nothing_to_change"),
        (json!({ "on": "yes" }), "bad_on"),
        (json!({ "allow": "me@example.org" }), "bad_allow"),
        (json!({ "allow": [1] }), "bad_allow"),
    ] {
        let r = run(&fx, &a, &g, Op::TestModeSet, true, body);
        assert_eq!((r.status, r.body["error"].clone()), (400, json!(code)));
    }
    let bad = json!({ "on": true, "allow": ["a@b.org", "not an address"] });
    let r = run(&fx, &a, &g, Op::TestModeSet, true, bad);
    assert_eq!(r.status, 422, "{:?}", r.body);
    assert_eq!(r.body["address"], "not an address");
    assert!(!testmode::state(&fx.ctx()).unwrap().on);
    assert!(log_rows(&fx).is_empty());
}

#[test]
fn routes_mount_get_and_put_under_admin_test_mode() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use lilith_sdk::Plugin;
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;
    let fx = Arc::new(Mutex::new(Fx::new()));
    let f = fx.clone();
    let plugin = mail::Mail::default().with_admin(move |call| {
        let (fx, s) = (f.lock().unwrap(), MemSealer::new());
        mail::admin::handle(&admin_of(&s), &fx.ctx(), &user(&[PERM], false), &call, NOW)
    });
    let r = plugin.routes().unwrap();
    let req = |m: &str| {
        let b = Request::builder().method(m).uri("/admin/test-mode");
        let b = b.header("cookie", "s=x").header("x-csrf-token", "good");
        b.body(Body::from(r#"{"on":true}"#)).unwrap()
    };
    let put = block_on(r.clone().oneshot(req("PUT"))).unwrap();
    assert_eq!(put.status(), StatusCode::OK);
    assert_eq!(
        block_on(r.oneshot(req("GET"))).unwrap().status(),
        StatusCode::OK
    );
    assert!(testmode::state(&fx.lock().unwrap().ctx()).unwrap().on);
}
