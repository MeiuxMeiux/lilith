//! Lilith review 2026-11-23 G1: one agent token cannot flood staging. Over the per-minute
//! rate or the undecided backlog, ingest is refused as `Busy` (429 on the route) and
//! nothing is written; another token is unaffected; the rate window slides.

mod common;

use common::rig;
use lilith_plugin_dantalion::{Error, Staging, MAX_BACKLOG, MAX_PER_MINUTE};
use serde_json::json;

fn batch(from: usize, n: usize) -> String {
    let items: Vec<_> = (from..from + n)
        .map(|i| {
            json!({"id": format!("c{i}"), "kind": "post", "community": "nocturne",
            "title": "Moth", "body": "lantern", "created": 1_790_000_100})
        })
        .collect();
    json!({ "items": items }).to_string()
}

#[test]
fn rate_and_backlog_caps_refuse_without_writing() {
    let r = rig();
    let s = Staging(r.archive.clone());
    let mut next = 0;
    let per = 500;
    for _ in 0..(MAX_PER_MINUTE as usize / per) {
        s.ingest("agent:t1", &batch(next, per)).unwrap();
        next += per;
    }
    let e = s.ingest("agent:t1", &batch(next, 1)).unwrap_err();
    assert!(matches!(e, Error::Busy(_)), "{e}");
    assert_eq!(
        s.pending().unwrap().len(),
        MAX_PER_MINUTE as usize,
        "nothing written"
    );
    s.ingest("agent:t2", &batch(90_000, 1))
        .expect("other token unaffected");
    let minutes = (MAX_BACKLOG - MAX_PER_MINUTE) / MAX_PER_MINUTE;
    for _ in 0..minutes {
        r.advance(61_000);
        for _ in 0..(MAX_PER_MINUTE as usize / per) {
            s.ingest("agent:t1", &batch(next, per))
                .expect("rate window slid");
            next += per;
        }
    }
    r.advance(61_000);
    match s.ingest("agent:t1", &batch(next, 1)) {
        Err(Error::Busy(m)) => assert!(m.contains("await review"), "{m}"),
        other => panic!("backlog cap: {other:?}"),
    }
}
