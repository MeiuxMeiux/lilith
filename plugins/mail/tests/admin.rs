//! M8-05a admin API: auth pipeline, masking, compose, deliverability without egress.

use crate::common;

use common::admin::{admin_of, outbox_count, run, user, FakeGate, ALL};
use common::{Fx, MemSealer, NOW};
use mail::admin::{Op, Who};
use serde_json::json;

fn compose_body(key: &str, to: &str) -> serde_json::Value {
    json!({ "idem_key": key, "to": to, "subject": "Nocturne", "text": "Hi." })
}

#[test]
fn csrf_missing_is_403_and_nothing_queued() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let body = compose_body("k1", "reader@nocturne.example");
    let r = run(
        &fx,
        &admin_of(&s),
        &user(ALL, false),
        Op::Compose,
        false,
        body,
    );
    assert_eq!((r.status, r.body["error"].as_str()), (403, Some("csrf")));
    assert_eq!(outbox_count(&fx), 0);
}

#[test]
fn member_agent_and_nobody_refused() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let a = admin_of(&s);
    let member = user(&[], false);
    for op in [
        Op::InboxList { before: None },
        Op::Deliverability,
        Op::Outbox,
    ] {
        assert_eq!(run(&fx, &a, &member, op, false, json!(null)).status, 403);
    }
    let body = compose_body("k2", "reader@nocturne.example");
    assert_eq!(
        run(&fx, &a, &member, Op::Compose, true, body.clone()).status,
        403
    );
    let agent = FakeGate {
        who: Who::Agent {
            id: "agent-1".into(),
        },
        ..user(&[], false)
    };
    assert_eq!(
        run(&fx, &a, &agent, Op::Compose, true, body.clone()).status,
        403
    );
    let nobody = FakeGate {
        who: Who::Nobody,
        ..user(ALL, false)
    };
    assert_eq!(
        run(&fx, &a, &nobody, Op::Outbox, false, json!(null)).status,
        401
    );
    assert_eq!(outbox_count(&fx), 0);
}

#[test]
fn compose_is_idempotent_and_respects_suppression() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    let (a, g) = (admin_of(&s), user(ALL, false));
    let body = compose_body("k3", "reader@nocturne.example");
    let r = run(&fx, &a, &g, Op::Compose, true, body.clone());
    assert_eq!(
        (r.status, r.body["status"].as_str()),
        (200, Some("queued")),
        "{:?}",
        r.body
    );
    let again = run(&fx, &a, &g, Op::Compose, true, body);
    assert_eq!(
        (again.body["id"].clone(), again.body["created"].clone()),
        (r.body["id"].clone(), json!(false))
    );
    use mail::hooks::suppress::{suppress, Reason};
    suppress(
        &fx.ctx(),
        &s,
        "owl@nocturne.example",
        Reason::Complaint,
        None,
        NOW,
    )
    .unwrap();
    let r = run(
        &fx,
        &a,
        &g,
        Op::Compose,
        true,
        compose_body("k4", "Owl@nocturne.example"),
    );
    assert_eq!(
        (r.body["status"].as_str(), r.body["reason"].as_str()),
        (Some("held"), Some("suppressed"))
    );
    let bad = run(
        &fx,
        &a,
        &g,
        Op::Compose,
        true,
        compose_body("k5", "a@b\r\nBcc: x@y"),
    );
    assert_eq!(bad.status, 400);
}
