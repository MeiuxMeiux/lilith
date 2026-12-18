//! M8-05a broadcasts: dry-run count, send, agent refusal.

use crate::common;

use common::admin::{admin_of, draft, outbox_count, run, seed, user, ALL};
use common::{Fx, MemSealer};
use mail::admin::{Op, Who};
use serde_json::json;

#[test]
fn dry_run_counts_only_confirmed_unsubscribed_free_unsuppressed() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    seed(&fx, &s);
    let id = draft(&fx, &s);
    let r = run(
        &fx,
        &admin_of(&s),
        &user(ALL, false),
        Op::DryRun(id),
        false,
        json!(null),
    );
    assert_eq!(r.status, 200);
    assert_eq!(
        r.body["count"], 2,
        "pending, unsubscribed and suppressed excluded"
    );
    assert_eq!(r.body["estimate_micros"], 2 * mail::admin::PRICE_MICROS);
    assert_eq!(outbox_count(&fx), 0, "a dry run enqueues nothing");
}

#[test]
fn within_cap_enqueues_each_recipient_once() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    seed(&fx, &s);
    let id = draft(&fx, &s);
    let g = user(ALL, false);
    let r = run(
        &fx,
        &admin_of(&s),
        &g,
        Op::BroadcastSend(id),
        true,
        json!(null),
    );
    assert_eq!(
        (r.status, r.body["queued"].as_i64()),
        (200, Some(2)),
        "{:?}",
        r.body
    );
    assert_eq!(outbox_count(&fx), 2);
    let again = run(
        &fx,
        &admin_of(&s),
        &g,
        Op::BroadcastSend(id),
        true,
        json!(null),
    );
    assert_eq!(again.status, 409);
    assert_eq!(outbox_count(&fx), 2, "no second enqueue");
    let q = "SELECT count(*) FROM mail_outbox WHERE stream = 'broadcast' AND unsub_sub IS NOT NULL";
    let n: Vec<(i64,)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(
        n[0].0, 2,
        "every broadcast row carries its one-click unsubscribe ref"
    );
}

#[test]
fn agent_never_sends_a_broadcast() {
    let (fx, s) = (Fx::new(), MemSealer::new());
    seed(&fx, &s);
    let id = draft(&fx, &s);
    let mut g = user(ALL, false);
    g.who = Who::Agent {
        id: "agent-1".into(),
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
        (403, Some("agents_cannot_broadcast"))
    );
    assert_eq!(outbox_count(&fx), 0);
}
