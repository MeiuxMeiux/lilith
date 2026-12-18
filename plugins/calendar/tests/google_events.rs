//! DS-16 events and busy time on recorded fixtures: write on accept (409 = update in
//! place), delete on cancel (gone is fine), a lost answer and hand-made drift healed by
//! reconcile.

mod google_kit;
use google_kit::*;

use std::sync::Arc;

use lilith_plugin_calendar::google::{event_id, Google, Reconciled};
use lilith_plugin_calendar::CalendarProvider;

fn provider(r: &Rig, fx: Fx, v: Vault) -> (Google, Arc<Fx>) {
    let fx = Arc::new(fx);
    let g = Google {
        cal: r.cal.clone(),
        wire: fx.clone(),
        keep: Arc::new(v),
    };
    (g, fx)
}

fn one(uid: &str) -> String {
    format!("{}/{}", events_url(), event_id(uid))
}

#[test]
fn accept_writes_and_cancel_deletes() {
    let (r, fx, v) = connected();
    fx.on("POST", &events_url(), 200, "event.json");
    fx.on("DELETE", &one("req-1"), 204, "empty.txt");
    let (g, fx) = provider(&r, fx, v);
    let id = g.upsert(&gig("req-1")).unwrap();
    assert_eq!(id, event_id("req-1"));
    let body = fx.last().json.unwrap();
    for p in [
        &id,
        "2026-11-28T20:00:00Z",
        "2026-11-29T01:00:00Z",
        "\"opaque\"",
    ] {
        assert!(body.contains(p), "{p} in {body}");
    }
    g.remove(&id).unwrap();
    g.remove(&id).unwrap();
    g.remove("not-ours").unwrap();
    assert_eq!(
        fx.count("DELETE", &one("req-1")),
        1,
        "a deleted event is not deleted twice"
    );
}

#[test]
fn existing_id_updates_in_place() {
    let (r, fx, v) = connected();
    fx.on("POST", &events_url(), 409, "error_409.json");
    fx.on("PUT", &one("req-2"), 200, "event.json");
    let (g, fx) = provider(&r, fx, v);
    g.upsert(&gig("req-2")).unwrap();
    assert_eq!(fx.count("PUT", &one("req-2")), 1);
}

#[test]
fn lost_answer_and_drift_are_reconciled() {
    let (r, fx, v) = connected();
    let w = |e| r.cal.google_reconcile(&fx, &v, e).unwrap();
    assert!(
        r.cal.google_write(&fx, &v, &gig("req-3")).is_err(),
        "no answer"
    );
    fx.on("POST", &events_url(), 200, "event.json");
    let want = [gig("req-3")];
    assert_eq!(
        w(&want),
        Reconciled {
            written: 1,
            removed: 0,
            failed: 0
        }
    );
    fx.on("GET", &one("req-3"), 200, "event.json");
    assert_eq!(
        w(&want),
        Reconciled::default(),
        "in step: read back, nothing written"
    );
    fx.only("GET", &one("req-3"), 200, "event_moved.json");
    fx.on("GET", &one("req-3"), 200, "event.json");
    assert_eq!(w(&want).written, 1, "moved by hand: written back");
    fx.only("GET", &one("req-3"), 200, "event_cancelled.json");
    fx.on("GET", &one("req-3"), 200, "event.json");
    assert_eq!(w(&want).written, 1, "cancelled by hand: written back");
    fx.on("DELETE", &one("req-3"), 410, "error_410.json");
    assert_eq!(
        w(&[]),
        Reconciled {
            written: 0,
            removed: 1,
            failed: 0
        }
    );
    assert_eq!(w(&[]), Reconciled::default(), "deleted rows stay deleted");
}
