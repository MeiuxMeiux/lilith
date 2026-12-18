//! The archive HTTP adapter over a recorded replay (tests never touch the network; the
//! host's Fetch is lilith-egress). Paths are built from settings, pages land in order.

mod common;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use common::{pace, rig};
use lilith_plugin_dantalion::{ArchiveApi, ArchiveSource, Fetch, Kind, PageReq, Source, Step};

/// Answers only recorded paths; logs every path asked.
struct Replay(BTreeMap<String, serde_json::Value>, Mutex<Vec<String>>);

impl Fetch for Replay {
    fn get(&self, path: &str) -> Result<String, String> {
        self.1.lock().unwrap().push(path.into());
        match path {
            p if p.contains("broken") => Ok("{not json".into()),
            p => self
                .0
                .get(p)
                .map(|v| v.to_string())
                .ok_or(format!("no recording for {p}")),
        }
    }
}

fn replay() -> Arc<Replay> {
    let text = include_str!("fixtures/archive-replay.json");
    Arc::new(Replay(
        serde_json::from_str(text).unwrap(),
        Mutex::new(vec![]),
    ))
}

#[test]
fn a_recorded_backfill_lands_every_page_and_stops() {
    let r = rig();
    r.watches()
        .add("nocturne", 1_789_999_000, "archive", "")
        .unwrap();
    let rep = replay();
    let src = ArchiveSource::new("archive", ArchiveApi::default(), rep.clone());
    let steps = r.worker(pace(), Arc::new(src)).run(100).unwrap();
    assert!(
        steps.iter().all(|s| matches!(s, Step::Fetched { .. })),
        "{steps:?}"
    );
    assert_eq!(
        rep.1.lock().unwrap().len(),
        3,
        "comments page + two post pages"
    );
    assert_eq!(r.archive.count(None).unwrap(), 6);
    let p = r.archive.item("ap3").unwrap().unwrap();
    assert_eq!(
        (p.title.as_str(), p.kind.as_str()),
        ("Nocturne archive post 3", "post")
    );
}

#[test]
fn paths_follow_the_settings() {
    let api = ArchiveApi {
        posts: "/v2/p".into(),
        comments: "/v2/c".into(),
        community_param: "group".into(),
    };
    let req = PageReq {
        community: "nocturne",
        kind: Kind::Comment,
        before: Some(9),
        after: 1,
        limit: 5,
    };
    assert_eq!(
        api.path(&req),
        "/v2/c?group=nocturne&after=1&limit=5&sort=desc&before=9"
    );
}

#[test]
fn bad_bodies_and_unrecorded_paths_are_errors_not_panics() {
    let rep = replay();
    let api = ArchiveApi {
        posts: "/broken".into(),
        ..ArchiveApi::default()
    };
    let src = ArchiveSource::new("archive", api, rep.clone());
    let req = PageReq {
        community: "nocturne",
        kind: Kind::Post,
        before: None,
        after: 0,
        limit: 4,
    };
    assert!(src.page(&req).unwrap_err().starts_with("bad json"));
    let src = ArchiveSource::new("archive", ArchiveApi::default(), rep);
    assert!(src.page(&req).unwrap_err().starts_with("no recording"));
}
