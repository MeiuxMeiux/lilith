//! DD-15/DD-11: `/api/notify/me*` (my notification switches) through the admin runner.

use crate::common;

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::admin::{admin_of, run, user};
use common::{block_on, Fx, MemSealer, NOW};
use lilith_sdk::Plugin;
use mail::admin::{self, Op, Who};
use mail::notify::Kind;
use serde_json::{json, Value};
use tower::ServiceExt;

fn kind(v: &Value, k: &str) -> Value {
    v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["kind"] == k)
        .cloned()
        .unwrap()
}

#[test]
fn get_answers_role_defaults_and_the_digest_time() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let staff = run(
        &fx,
        &admin_of(&s),
        &user(&[admin::PERM_VIEW], false),
        Op::NotifyMe,
        false,
        Value::Null,
    );
    assert_eq!(staff.status, 200, "{:?}", staff.body);
    assert_eq!(staff.body["kinds"].as_array().unwrap().len(), 8);
    assert_eq!(kind(&staff.body, "digest.daily")["on"], true);
    assert_eq!(kind(&staff.body, "reminder")["on"], false);
    assert_eq!(staff.body["digest"]["time"], "18:00");
    // No mail permission = customer defaults; no perm is needed to read your own.
    let guardian = run(
        &fx,
        &admin_of(&s),
        &user(&[], false),
        Op::NotifyMe,
        false,
        Value::Null,
    );
    assert_eq!(guardian.status, 200);
    assert_eq!(kind(&guardian.body, "digest.daily")["on"], false);
    assert_eq!(kind(&guardian.body, "reminder")["on"], true);
}

#[test]
fn puts_need_csrf_and_persist_per_user() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let (a, g) = (admin_of(&s), user(&[], false));
    let off = json!({ "on": false });
    let r = run(
        &fx,
        &a,
        &g,
        Op::NotifyKind(Kind::Payment),
        false,
        off.clone(),
    );
    assert_eq!((r.status, r.body["error"].clone()), (403, json!("csrf")));
    let r = run(&fx, &a, &g, Op::NotifyKind(Kind::Payment), true, off);
    assert_eq!(r.body, json!({ "kind": "payment", "on": false }));
    let r = run(
        &fx,
        &a,
        &g,
        Op::NotifyDigest,
        true,
        json!({ "time": "07:30" }),
    );
    assert_eq!(r.body, json!({ "time": "07:30", "tz": "" }));
    for bad in [
        json!({ "time": "7:30" }),
        json!({ "time": "24:00" }),
        json!({}),
    ] {
        assert_eq!(run(&fx, &a, &g, Op::NotifyDigest, true, bad).status, 400);
    }
    assert_eq!(
        run(&fx, &a, &g, Op::NotifyKind(Kind::Waitlist), true, json!({})).status,
        400
    );
    let me = run(&fx, &a, &g, Op::NotifyMe, false, Value::Null).body;
    assert_eq!(kind(&me, "payment")["on"], false);
    assert_eq!(me["digest"]["time"], "07:30");
    let mut other = user(&[], false);
    other.who = Who::User {
        id: "u-other".into(),
        csrf_ok: false,
        stepped_up: false,
    };
    let them = run(&fx, &a, &other, Op::NotifyMe, false, Value::Null).body;
    assert_eq!(kind(&them, "payment")["on"], true);
}

#[test]
fn nobody_and_agents_are_refused() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let mut g = user(&[admin::PERM_VIEW], false);
    g.who = Who::Nobody;
    assert_eq!(
        run(&fx, &admin_of(&s), &g, Op::NotifyMe, false, Value::Null).status,
        401
    );
    g.who = Who::Agent { id: "a1".into() };
    let r = run(&fx, &admin_of(&s), &g, Op::NotifyMe, false, Value::Null);
    assert_eq!(
        (r.status, r.body["error"].clone()),
        (403, json!("users_only"))
    );
}

#[test]
fn routes_mount_under_api_notify_me() {
    let fx = Arc::new(Mutex::new(Fx::new()));
    let f = fx.clone();
    let plugin = mail::Mail::default().with_admin(move |call| {
        let (fx, s) = (f.lock().unwrap(), MemSealer::new());
        admin::handle(&admin_of(&s), &fx.ctx(), &user(&[], false), &call, NOW)
    });
    let r = plugin.routes().unwrap();
    let req = |m: &str, p: &str| {
        let b = Request::builder()
            .method(m)
            .uri(p)
            .header("cookie", "s=x")
            .header("x-csrf-token", "good");
        b.body(Body::from(r#"{"on":false}"#)).unwrap()
    };
    let got = block_on(r.clone().oneshot(req("GET", "/api/notify/me"))).unwrap();
    assert_eq!(got.status(), StatusCode::OK);
    let put = block_on(
        r.clone()
            .oneshot(req("PUT", "/api/notify/me/kinds/payment")),
    )
    .unwrap();
    assert_eq!(put.status(), StatusCode::OK);
    let bad = block_on(r.oneshot(req("PUT", "/api/notify/me/kinds/nope"))).unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
}
