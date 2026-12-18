//! M8-02 suppression: complaint/hard bounce append a row, the drain never sends to a
//! suppressed address (queued before or after), history is append-only.

use crate::common;

use common::{block_on, hook, msg, suppressions as rows, Fx, NOW};
use lilith_store::params;
use mail::hooks::{suppress, Kind, Reply};
use mail::send::{drain, enqueue, outbox, Limits, Status, Stream};

fn held_reason(fx: &Fx, key: &str) -> (Option<Status>, Option<String>) {
    let q = "SELECT last_error FROM mail_outbox WHERE idem_key = ?1";
    let e: Vec<(Option<String>,)> = fx.store.read(|c| c.all(q, params![key])).unwrap();
    (outbox::status(&fx.ctx(), key).unwrap(), e[0].0.clone())
}

#[test]
fn complaint_suppresses_and_next_send_is_held_never_sent() {
    let fx = Fx::new();
    let r = hook(
        &fx,
        Kind::Events,
        include_str!("fixtures/hooks/complaint.json"),
    );
    assert_eq!(r, Reply::Accepted);
    assert_eq!(
        rows(&fx),
        vec![("reader@nocturne.example".into(), 1, "complaint".into())]
    );
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("after-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!(d.sent, 0, "{d:?}");
    assert!(
        fx.egress.seen.lock().unwrap().is_empty(),
        "suppressed mail reached egress"
    );
    assert_eq!(
        held_reason(&fx, "after-1"),
        (Some(Status::Held), Some("suppressed".into()))
    );
}

#[test]
fn rows_queued_before_the_suppression_are_held_too() {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("before-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let mut other = msg("other-1", Stream::Transactional);
    other.to = "someone.else@nocturne.example".into();
    enqueue(&fx.ctx(), &fx.sealer, &other, NOW).unwrap();
    hook(
        &fx,
        Kind::Events,
        include_str!("fixtures/hooks/complaint.json"),
    );
    assert_eq!(
        held_reason(&fx, "before-1"),
        (Some(Status::Held), Some("suppressed".into()))
    );
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    assert_eq!(d.sent, 1, "only the other address goes out: {d:?}");
    let seen = fx.egress.seen.lock().unwrap();
    let body = String::from_utf8(seen[0].body.clone().unwrap()).unwrap();
    assert!(body.contains("someone.else@nocturne.example"), "{body}");
}

#[test]
fn a_retry_back_to_queued_is_held_when_suppressed_meanwhile() {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("retry-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let claimed = outbox::claim(&fx.ctx(), NOW).unwrap().unwrap();
    suppress::suppress(
        &fx.ctx(),
        &fx.sealer,
        "reader@nocturne.example",
        suppress::Reason::Manual,
        None,
        NOW,
    )
    .unwrap();
    outbox::finish(&fx.ctx(), claimed.id, Status::Queued, Some("timeout"), NOW).unwrap();
    assert_eq!(
        held_reason(&fx, "retry-1"),
        (Some(Status::Held), Some("suppressed".into()))
    );
}

#[test]
fn unsuppress_appends_and_rows_cannot_be_changed_or_deleted() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    suppress::suppress(
        &ctx,
        &fx.sealer,
        "reader@nocturne.example",
        suppress::Reason::Manual,
        None,
        NOW,
    )
    .unwrap();
    suppress::unsuppress(&ctx, &fx.sealer, "Reader@nocturne.example", NOW + 1).unwrap();
    assert_eq!(rows(&fx).len(), 2, "history kept");
    assert!(!suppress::is_suppressed(&ctx, &fx.sealer, "reader@nocturne.example").unwrap());
    enqueue(
        &ctx,
        &fx.sealer,
        &msg("again-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    assert_eq!(
        outbox::status(&ctx, "again-1").unwrap(),
        Some(Status::Queued)
    );
    let upd = fx
        .store
        .write(|c| c.execute("UPDATE mail_suppressions SET active = 1 WHERE id = 2", []));
    assert!(upd.is_err(), "update refused");
    let del = fx
        .store
        .write(|c| c.execute("DELETE FROM mail_suppressions WHERE id = 1", []));
    assert!(del.is_err(), "delete refused");
    assert_eq!(rows(&fx).len(), 2);
}
