//! M8-05a/c broadcasts: over-cap refusal (401 StepUp, then 403; nothing enqueued),
//! owner-only raise text.

use crate::common;

use common::admin::{admin_of, draft, outbox_count, run, seed, user, ALL};
use common::{Fx, MemSealer};
use mail::admin::{Budget, Op, Who, HOW_TO_RAISE};
use serde_json::json;

#[test]
fn over_cap_without_step_up_is_401_step_up_and_enqueues_nothing() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    seed(&fx, &s);
    let id = draft(&fx, &s);
    let mut g = user(ALL, false);
    g.budget = Budget {
        cap: 1_000,
        spent: 0,
    };
    let r = run(
        &fx,
        &admin_of(&s),
        &g,
        Op::BroadcastSend(id),
        true,
        json!(null),
    );
    assert_eq!(r.status, 401);
    assert_eq!(r.body["error"], "step_up_required");
    assert!(r.wants_step_up());
    assert_eq!(r.body["over_cap"], true, "facts ride along for the UI");
    assert_eq!(outbox_count(&fx), 0);
    // A fresh step-up does not raise the cap: still refused, still nothing queued.
    g.who = Who::User {
        id: "u-admin".into(),
        csrf_ok: false,
        stepped_up: true,
    };
    let r = run(
        &fx,
        &admin_of(&s),
        &g,
        Op::BroadcastSend(id),
        true,
        json!(null),
    );
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (403, Some("cap_exceeded"))
    );
    assert_eq!(outbox_count(&fx), 0);
}

#[test]
fn zero_cap_explains_how_the_owner_raises_it() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    seed(&fx, &s);
    let id = draft(&fx, &s);
    let mut g = user(ALL, false);
    g.budget = Budget::default();
    let r = run(&fx, &admin_of(&s), &g, Op::DryRun(id), false, json!(null));
    assert_eq!(r.body["over_cap"], true);
    assert_eq!(r.body["how_to_raise"], HOW_TO_RAISE);
    let r = run(
        &fx,
        &admin_of(&s),
        &g,
        Op::BroadcastSend(id),
        true,
        json!(null),
    );
    assert_eq!(r.status, 401);
    let why = r.body["how_to_raise"].as_str().unwrap();
    assert!(
        why.contains("Only the owner") && why.contains("step-up"),
        "{why}"
    );
    assert_eq!(outbox_count(&fx), 0);
}
