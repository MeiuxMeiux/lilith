//! M8-02 delivery events: hard vs soft bounce, delivery stamps the outbox only.

use crate::common;

use common::{block_on, hook, msg, suppressions as rows, Fx, NOW};
use mail::hooks::{self, secret, suppress, Call, Kind, Reply};
use mail::send::{drain, enqueue, Limits, Stream};

#[test]
fn hard_bounce_suppresses_normalized_soft_bounce_does_not() {
    let fx = Fx::new();
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    for (f, kind) in [
        (
            include_str!("fixtures/hooks/bounce_soft.json"),
            Kind::Events,
        ),
        (
            include_str!("fixtures/hooks/bounce_hard.json"),
            Kind::Events,
        ),
    ] {
        let call = Call {
            secret: s.clone(),
            kind,
            body: f.as_bytes().to_vec(),
        };
        assert_eq!(
            hooks::handle(&fx.ctx(), &fx.sealer, &call, NOW),
            Reply::Accepted
        );
    }
    assert_eq!(
        rows(&fx),
        vec![(
            "gone.reader@nocturne.example".into(),
            1,
            "hard_bounce".into()
        )]
    );
    assert!(
        !suppress::is_suppressed(&fx.ctx(), &fx.sealer, "busy.reader@nocturne.example").unwrap()
    );
}

#[test]
fn delivery_stamps_the_sent_row_only() {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("d-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap();
    let r = hook(
        &fx,
        Kind::Events,
        include_str!("fixtures/hooks/delivery.json"),
    );
    assert_eq!(r, Reply::Accepted);
    let q = "SELECT status, delivered_ms FROM mail_outbox WHERE idem_key = 'd-1'";
    let row: Vec<(String, Option<i64>)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(row, vec![("sent".into(), Some(NOW))]);
    assert!(rows(&fx).is_empty(), "delivery never suppresses");
}
