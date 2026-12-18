//! W4-09 state machine: the happy path end to end (publish writes a content post
//! through content's API), illegal moves typed, permissions read live, every move
//! logged and audited in the same tx, rejected is a state and nothing is deleted.
mod common;

use common::*;
use lilith_plugin_content::{Revisions, Status};
use lilith_plugin_desk::{Action, Edit, Error, Kind, State};
use serde_json::json;
use std::sync::Arc;

fn fill(r: &Rig, id: &str) {
    let e = Edit {
        headline: Some("Nocturne ships night mode".into()),
        byline: Some("Nocturne Desk".into()),
        splash: Some("media/splash-night.webp".into()),
        body: Some(good_body()),
    };
    r.desk.edit(WRITER, id, &e).unwrap();
}

#[test]
fn pitch_to_published_writes_content() {
    let r = rig("flow_happy");
    let s = r.desk.pitch(WRITER, Kind::Feature, "Night mode").unwrap();
    assert_eq!(s.state, State::Pitch);
    let s = r.desk.act(ED, &s.id, Action::Accept, "go").unwrap();
    assert_eq!(s.state, State::Accepted);
    r.desk.act(WRITER, &s.id, Action::Start, "").unwrap();
    fill(&r, &s.id);
    let s = r.desk.act(WRITER, &s.id, Action::Submit, "").unwrap();
    assert_eq!((s.state, s.node_id.clone()), (State::Pending, None));
    let e = r.desk.act(ED, &s.id, Action::Publish, "").unwrap_err();
    assert!(matches!(e, Error::Forbidden("desk.publish")), "{e}");
    let s = r.desk.act(OWNER, &s.id, Action::Publish, "ship").unwrap();
    assert_eq!(s.state, State::Published);

    let node = r.tree.get(s.node_id.as_deref().unwrap()).unwrap();
    assert_eq!(
        (node.status, node.title.as_str()),
        (Status::Published, "Nocturne ships night mode")
    );
    let revs = Revisions::new(r.store.clone(), Arc::new(|| T0));
    let h = revs.history(&node.id).unwrap();
    assert_eq!(json!(h[0].blocks), good_body());
    let set = r.tree.setting(&node.id, "desk.byline").unwrap().unwrap();
    assert_eq!(set.value, "Nocturne Desk");

    let acts: Vec<String> = r
        .audited()
        .iter()
        .map(|l| l.split(' ').nth(1).unwrap().to_string())
        .collect();
    let want = [
        "desk.file",
        "desk.accept",
        "desk.start",
        "desk.edit",
        "desk.submit",
        "desk.publish",
    ];
    assert_eq!(acts, want);
    assert_eq!(r.count("desk_transitions"), 6);
    let e = r.desk.act(OWNER, &s.id, Action::Reject, "").unwrap_err();
    assert!(matches!(
        e,
        Error::Illegal {
            from: State::Published,
            action: Action::Reject
        }
    ));
}

#[test]
fn illegal_moves_are_typed_and_change_nothing() {
    let r = rig("flow_illegal");
    let s = r.desk.pitch(WRITER, Kind::News, "Moonrise").unwrap();
    for a in [
        Action::Start,
        Action::Submit,
        Action::Return,
        Action::Publish,
    ] {
        let e = r.desk.act(OWNER, &s.id, a, "").unwrap_err();
        assert!(
            matches!(
                e,
                Error::Illegal {
                    from: State::Pitch,
                    ..
                }
            ),
            "{a}: {e}"
        );
        assert_eq!(e.status(), 409);
    }
    assert_eq!(r.desk.get(OWNER, &s.id).unwrap().state, State::Pitch);
    assert_eq!(r.count("desk_transitions"), 1, "only the filing");
}

#[test]
fn permissions_are_read_live() {
    let r = rig("flow_live");
    let s = r.desk.pitch(WRITER, Kind::Guide, "Setup guide").unwrap();
    let e = r.desk.act(WRITER, &s.id, Action::Accept, "").unwrap_err();
    assert!(matches!(e, Error::Forbidden("desk.accept")));
    r.set_role(WRITER, "editor");
    r.desk.act(WRITER, &s.id, Action::Accept, "").unwrap();
    r.set_role(WRITER, "none");
    let e = r.desk.act(WRITER, &s.id, Action::Start, "").unwrap_err();
    assert!(matches!(e, Error::Forbidden("desk.write")));
    assert!(matches!(
        r.desk.get(WRITER, &s.id),
        Err(Error::Forbidden("desk.view"))
    ));
}

#[test]
fn reject_from_every_open_state_keeps_rows() {
    let r = rig("flow_reject");
    let mut ids = Vec::new();
    for steps in 0..4 {
        let s = r.desk.pitch(WRITER, Kind::Column, "Column").unwrap();
        let path = [Action::Accept, Action::Start, Action::Submit];
        for a in path.iter().take(steps) {
            r.desk.act(OWNER, &s.id, *a, "").unwrap();
        }
        let s = r.desk.act(ED, &s.id, Action::Reject, "not for us").unwrap();
        assert_eq!(s.state, State::Rejected);
        ids.push(s.id);
    }
    assert_eq!(r.count("desk_stories"), 4, "rejected rows stay");
    for id in &ids {
        let e = r.desk.act(OWNER, id, Action::Accept, "").unwrap_err();
        assert!(matches!(
            e,
            Error::Illegal {
                from: State::Rejected,
                ..
            }
        ));
    }
}
