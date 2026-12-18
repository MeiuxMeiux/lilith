//! SEC1-P4: a disabled plugin's queued jobs stay queued (no attempt burned, no
//! dead-letter) and run on re-enable; a kind no plugin owns still fails as before.
#![cfg(feature = "content")]

use crate::rig;

use rig::{rig, Rig, Who};

async fn toggle(r: &Rig, w: &Who, id: &str, on: bool) -> u16 {
    let body = format!("{{\"enabled\":{on}}}");
    let url = format!("/admin/api/plugins/{id}");
    r.call("PUT", &url, Some(w), true, Some(&body)).await.0
}

/// Booted before any tokio runtime exists, so boot spawns no background ticker
/// (`wire::spawn_ticker` needs a current runtime): only this test's ticks drain the
/// queue. Under load a real 60 s ticker could run the held job mid-test.
#[test]
fn disabled_plugin_job_waits_then_runs_on_re_enable() {
    let r = rig();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(body(&r));
}

async fn body(r: &Rig) {
    let st = r.booted.state.clone();
    let q = lilithd::wire::queue(&st.store);
    let now = lilithd::wire::now_ms();
    let owner = r.step_up(&r.owner());
    assert_eq!(toggle(r, &owner, "content", true).await, 200);
    let job = q
        .enqueue(lilithd::wire::PUBLISH_JOB, "", Some("held"), 3)
        .unwrap()
        .id;
    let ghost = q.enqueue("ghost.kind", "", None, 3).unwrap().id;
    assert_eq!(toggle(r, &owner, "content", false).await, 200);

    for _ in 0..4 {
        lilithd::wire::tick(&st.plugins, &q, now).unwrap();
    }
    let s = q.state(&job).unwrap().unwrap();
    assert_eq!((s.status.as_str(), s.attempts), ("queued", 0), "held");
    assert_eq!(s.last_error, None);
    // Nothing enabled handles a recurring kind: tick returns before draining.
    assert_eq!(q.state(&ghost).unwrap().unwrap().attempts, 0);

    assert_eq!(toggle(r, &owner, "content", true).await, 200);
    lilithd::wire::tick(&st.plugins, &q, now).unwrap();
    let s = q.state(&job).unwrap().unwrap();
    assert_eq!(
        (s.status.as_str(), s.attempts),
        ("done", 1),
        "ran on re-enable"
    );
    let g = q.state(&ghost).unwrap().unwrap();
    assert_eq!(g.attempts, 1, "a kind no plugin owns still fails");
}
