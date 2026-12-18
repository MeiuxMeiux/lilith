//! Off the hot path: a full queue or a gone worker drops the hit, never blocks.

use lilith_plugin_visits::{Counter, Hit};

#[test]
fn a_full_queue_drops_instead_of_waiting() {
    let (c, rx) = Counter::channel(1);
    let hit = || Hit {
        path: "/".into(),
        ref_host: String::new(),
        device: "desktop",
        country: "unknown".into(),
        anon: false,
        ip: String::new(),
        ua: String::new(),
    };
    assert!(c.offer(hit()));
    assert!(!c.offer(hit()), "second hit must drop, not block");
    drop(rx);
    assert!(!c.offer(hit()), "worker gone = dropped");
}
