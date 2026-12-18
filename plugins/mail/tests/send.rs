//! M8-01: outbox -> Postmark through egress replay (hand-written fixtures only).

use crate::common;

use common::{block_on, msg, Fx, NOW};
use lilith_store::params;
use mail::send::{drain, enqueue, outbox, settings, Limits, Status, Stream};
use mail::send::{SECRET_REF, TOKEN_SECRET};

fn q(fx: &Fx, m: &mail::send::Message) -> mail::send::Enqueued {
    enqueue(&fx.ctx(), &fx.sealer, m, NOW).unwrap()
}

fn run(fx: &Fx, lim: Limits, now: i64) -> mail::send::Drained {
    block_on(drain(&fx.ctx(), &fx.sealer, lim, now)).unwrap()
}

fn st(fx: &Fx, key: &str) -> Option<Status> {
    outbox::status(&fx.ctx(), key).unwrap()
}

#[test]
fn transactional_send_goes_through_egress_and_is_sent() {
    let fx = Fx::new();
    q(&fx, &msg("welcome-1", Stream::Transactional));
    let d = run(&fx, Limits::default(), NOW);
    assert_eq!(d.sent, 1, "{d:?}");
    assert_eq!(st(&fx, "welcome-1"), Some(Status::Sent));
    let seen = fx.egress.seen.lock().unwrap();
    let r = &seen[0];
    assert_eq!(
        (r.method.as_str(), r.capability.as_str()),
        ("POST", "mail:send")
    );
    assert_eq!(r.url, "https://api.postmarkapp.com/email");
    let body = String::from_utf8(r.body.clone().unwrap()).unwrap();
    assert!(body.contains("\"MessageStream\":\"outbound\""), "{body}");
    // The plugin sent only the ref; the scoped egress swapped in the vault value.
    let plain = format!("{:?}", r.headers);
    assert!(
        !plain.contains(SECRET_REF) && !plain.contains("X-Postmark"),
        "{plain}"
    );
    let tok = ("x-postmark-server-token".into(), TOKEN_SECRET.into(), true);
    assert_eq!(r.secrets, vec![tok]);
    let id: Vec<(String,)> = fx
        .store
        .read(|c| c.all("SELECT provider_id FROM mail_outbox", []))
        .unwrap();
    assert_eq!(id[0].0, "0a1b2c3d-nocturne-fixture");
}

#[test]
fn duplicate_idempotency_key_sends_once() {
    let fx = Fx::new();
    let a = q(&fx, &msg("receipt-7", Stream::Transactional));
    let b = q(&fx, &msg("receipt-7", Stream::Transactional));
    assert!(a.created && !b.created && a.id == b.id);
    run(&fx, Limits::default(), NOW);
    // A replay after the send is also a no-op: the key stays taken forever.
    let c = q(&fx, &msg("receipt-7", Stream::Transactional));
    assert!(!c.created);
    run(&fx, Limits::default(), NOW);
    assert_eq!(fx.egress.seen.lock().unwrap().len(), 1);
}

#[test]
fn kill_switch_stops_sends_mid_queue() {
    let fx = Fx::new();
    for k in ["k1", "k2", "k3", "k4"] {
        q(&fx, &msg(k, Stream::Transactional));
    }
    // An admin flips the switch while the first message is in flight.
    fx.after_send(|n, store| {
        if n == 1 {
            let q = "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, 'on', 0)";
            store
                .write(|c| c.execute(q, params!["kill_switch"]))
                .unwrap();
        }
    });
    let d = run(&fx, Limits::default(), NOW);
    assert!(d.killed && d.sent == 1, "{d:?}");
    assert_eq!(st(&fx, "k1"), Some(Status::Sent));
    for k in ["k2", "k3", "k4"] {
        assert_eq!(st(&fx, k), Some(Status::Queued), "{k}");
    }
    // Switching it off resumes the rest.
    settings::set_kill(&fx.ctx(), false, NOW).unwrap();
    let d = run(&fx, Limits::default(), NOW);
    assert_eq!(d.sent, 3);
}

#[test]
fn broadcast_is_refused_at_the_zero_cap_and_held() {
    let fx = Fx::new();
    q(&fx, &msg("launch-news", Stream::Broadcast));
    let d = run(&fx, Limits::default(), NOW);
    assert_eq!((d.held, d.sent), (1, 0), "{d:?}");
    assert_eq!(st(&fx, "launch-news"), Some(Status::Held));
    let err: Vec<(Option<String>,)> = fx
        .store
        .read(|c| c.all("SELECT last_error FROM mail_outbox", []))
        .unwrap();
    assert!(err[0].0.as_deref().unwrap().contains("ledger refused"));
    // Held is not retried by the next run.
    let d = run(&fx, Limits::default(), NOW);
    assert_eq!(d, Default::default());
}

#[test]
fn rate_limit_caps_each_run_and_the_minute_window() {
    let fx = Fx::new();
    for i in 0..5 {
        q(&fx, &msg(&format!("r{i}"), Stream::Transactional));
    }
    let lim = Limits {
        per_minute: 3,
        per_run: 2,
    };
    let d = run(&fx, lim, NOW);
    assert!(d.limited && d.sent == 2, "{d:?}");
    let d = run(&fx, lim, NOW + 1);
    assert!(d.limited && d.sent == 1, "window allows one more: {d:?}");
    let d = run(&fx, lim, NOW + 61_000);
    assert_eq!(d.sent, 2, "window rolled over");
}

#[test]
fn outbox_rows_are_never_deleted() {
    let fx = Fx::new();
    q(&fx, &msg("keep", Stream::Transactional));
    let r = fx
        .ctx()
        .execute("DELETE FROM mail_outbox WHERE idem_key = ?1", &[&"keep"]);
    assert!(r.is_err(), "trigger must refuse deletes");
    assert_eq!(st(&fx, "keep"), Some(Status::Queued));
}
