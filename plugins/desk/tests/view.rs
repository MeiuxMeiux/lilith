//! W4-09c read views: `rows` and `view` carry the live review lock (holder id + expiry)
//! or null; release and expiry clear it; both need desk.view.
mod common;

use common::*;
use lilith_plugin_desk::lock::LOCK_MS;
use lilith_plugin_desk::{Action, Kind, State};
use serde_json::{json, to_value};

fn pending(r: &Rig) -> String {
    let s = r
        .desk
        .pitch(WRITER, Kind::Feature, "Nocturne night shift")
        .unwrap();
    for a in [Action::Accept, Action::Start, Action::Submit] {
        r.desk.act(OWNER, &s.id, a, "").unwrap();
    }
    s.id
}

#[test]
fn rows_and_view_carry_the_live_lock() {
    let r = rig("view_lock");
    let id = pending(&r);
    let rows = to_value(r.desk.rows(ED2, State::Pending).unwrap()).unwrap();
    assert_eq!(rows[0]["id"], json!(id));
    assert_eq!(rows[0]["headline"], json!("Nocturne night shift"));
    assert_eq!(
        (rows[0]["state"].clone(), rows[0]["kind"].clone()),
        (json!("pending"), json!("feature"))
    );
    assert_eq!(rows[0]["author"], json!(WRITER));
    assert_eq!(rows[0]["lock"], json!(null));
    assert_eq!(
        to_value(r.desk.view(ED2, &id).unwrap()).unwrap()["lock"],
        json!(null)
    );

    r.desk.lock(ED, &id).unwrap();
    let want = json!({ "holder": ED, "expires_at": T0 + LOCK_MS });
    let rows = to_value(r.desk.rows(ED2, State::Pending).unwrap()).unwrap();
    assert_eq!(rows[0]["lock"], want);
    let v = to_value(r.desk.view(ED2, &id).unwrap()).unwrap();
    assert_eq!(
        (v["lock"].clone(), v["state"].clone()),
        (want, json!("pending"))
    );
    assert_eq!(
        v["headline"],
        json!("Nocturne night shift"),
        "story fields flattened"
    );

    r.desk.unlock(ED, &id).unwrap();
    assert_eq!(
        to_value(r.desk.view(ED2, &id).unwrap()).unwrap()["lock"],
        json!(null)
    );
    r.desk.lock(ED, &id).unwrap();
    r.advance(LOCK_MS + 1);
    let rows = to_value(r.desk.rows(ED2, State::Pending).unwrap()).unwrap();
    assert_eq!(rows[0]["lock"], json!(null), "expired lock reads as free");
}

#[test]
fn views_need_desk_view() {
    let r = rig("view_perm");
    let id = pending(&r);
    assert_eq!(r.desk.rows(BOT, State::Pending).unwrap_err().status(), 403);
    assert_eq!(r.desk.view(BOT, &id).unwrap_err().status(), 403);
    assert_eq!(r.desk.view(ED, "01NOPE").unwrap_err().status(), 404);
    assert!(r.desk.rows(ED, State::Draft).unwrap().is_empty());
}
