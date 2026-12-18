//! Forwarding loop guard: a thread forwards at most the hourly cap per target.

use crate::common;
mod sendas_fx;

use common::NOW;
use mail::send::{forward, verify};
use sendas_fx::*;

fn fwd(fx: &common::Fx) -> forward::Forwarded {
    forward::run(&fx.ctx(), &fx.sealer, NOW).unwrap()
}

fn press(fx: &common::Fx) -> i64 {
    let r: Vec<(i64,)> = rows(
        fx,
        "SELECT id FROM mail_addresses WHERE local_part = 'press'",
    );
    r[0].0
}

#[test]
fn a_thread_forwards_at_most_the_hourly_cap() {
    let fx = fx();
    let (_, t) = verify::add(&fx.ctx(), press(&fx), ALLOWED, NOW)
        .unwrap()
        .unwrap();
    verify::verify(&fx.ctx(), &t, NOW).unwrap().unwrap();
    for i in 0..7 {
        post(
            &fx,
            &to(
                "other_sender.json",
                "press@nocturne.example",
                &format!("pm-c-{i}"),
            ),
            i,
        );
        fwd(&fx);
    }
    let threads: Vec<(i64,)> = rows(&fx, "SELECT COUNT(DISTINCT thread_id) FROM mail_messages");
    assert_eq!(threads[0].0, 1, "same sender + subject threads together");
    let q: Vec<(i64, i64)> = rows(
        &fx,
        "SELECT COUNT(outbox_id), COUNT(skipped) FROM mail_forward_log",
    );
    assert_eq!(q[0], (forward::HOURLY_CAP, 7 - forward::HOURLY_CAP));
}
