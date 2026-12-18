//! Publish, point, rollback: manifests are frozen, the pointer log is append-only and
//! rollback names the manifest published before the current one.

use crate::common;

use common::{art, rel, sha, shelf};
use lilith_plugin_releases::Error;

#[test]
fn publish_points_the_channel_and_freezes_the_version() {
    let (s, _) = shelf("rel-publish");
    assert!(s.current("beta").unwrap().is_none());
    let r = s
        .publish(&rel("v0.1.0-beta", &[("linux", &sha('a'))]), "owner")
        .unwrap();
    let cur = s.current("beta").unwrap().unwrap();
    assert_eq!((cur.id, cur.version.as_str()), (r.id, "v0.1.0-beta"));
    assert_eq!(cur.artifacts, vec![art("linux", &sha('a'))]);
    assert!(
        s.current("stable").unwrap().is_none(),
        "channels are separate"
    );
    let again = s.publish(&rel("v0.1.0-beta", &[("linux", &sha('b'))]), "owner");
    assert!(matches!(again, Err(Error::Exists)));
    assert_eq!(
        s.release(r.id).unwrap().unwrap().artifacts[0].sha256,
        sha('a')
    );
}

#[test]
fn rollback_walks_back_and_logs_every_move() {
    let (s, _) = shelf("rel-rollback");
    assert!(matches!(s.rollback("beta", "owner"), Err(Error::NoRelease)));
    let one = s
        .publish(&rel("v0.1.0", &[("linux", &sha('a'))]), "owner")
        .unwrap();
    let two = s
        .publish(&rel("v0.1.1", &[("linux", &sha('b'))]), "owner")
        .unwrap();
    let three = s
        .publish(&rel("v0.1.2", &[("linux", &sha('c'))]), "owner")
        .unwrap();
    assert_eq!(s.rollback("beta", "owner").unwrap().id, two.id);
    assert_eq!(s.current("beta").unwrap().unwrap().id, two.id);
    assert_eq!(s.rollback("beta", "owner").unwrap().id, one.id);
    assert!(matches!(s.rollback("beta", "owner"), Err(Error::NoRelease)));
    assert_eq!(s.point("beta", three.id, "owner").unwrap().id, three.id);
    let log: Vec<(i64, String)> = s
        .history("beta")
        .unwrap()
        .into_iter()
        .map(|h| (h.0, h.1))
        .collect();
    let want = [
        (one.id, "publish"),
        (two.id, "publish"),
        (three.id, "publish"),
        (two.id, "rollback"),
        (one.id, "rollback"),
        (three.id, "point"),
    ];
    let want: Vec<(i64, String)> = want.iter().map(|(i, w)| (*i, (*w).to_string())).collect();
    assert_eq!(log, want);
    assert_eq!(s.list("beta").unwrap().len(), 3, "nothing deleted");
}

#[test]
fn point_refuses_another_channels_manifest() {
    let (s, _) = shelf("rel-point");
    let mut r = rel("v1.0.0", &[("linux", &sha('a'))]);
    r.channel = "stable".into();
    let st = s.publish(&r, "owner").unwrap();
    assert!(matches!(
        s.point("beta", st.id, "owner"),
        Err(Error::NoRelease)
    ));
    assert!(matches!(
        s.point("nightly", st.id, "owner"),
        Err(Error::Bad("channel"))
    ));
}

type Mutate = Box<dyn Fn(&mut lilith_plugin_releases::NewRelease)>;

#[test]
fn bad_shapes_are_refused_before_the_store() {
    let (s, _) = shelf("rel-bad");
    let ok = || rel("v0.2.0", &[("linux", &sha('a'))]);
    let cases: Vec<(&str, Mutate)> = vec![
        ("channel", Box::new(|r| r.channel = "../etc".into())),
        ("version", Box::new(|r| r.version = "0.2".into())),
        ("os", Box::new(|r| r.artifacts[0].os = "beos".into())),
        (
            "file_name",
            Box::new(|r| r.artifacts[0].file_name = "../x".into()),
        ),
        (
            "file_name",
            Box::new(|r| r.artifacts[0].file_name = ".hidden".into()),
        ),
        ("size", Box::new(|r| r.artifacts[0].size = 0)),
        ("sha256", Box::new(|r| r.artifacts[0].sha256 = sha('A'))),
        ("artifacts", Box::new(|r| r.artifacts.clear())),
        (
            "duplicate target",
            Box::new(|r| r.artifacts.push(r.artifacts[0].clone())),
        ),
        ("notes", Box::new(|r| r.notes = "n".repeat(4001))),
    ];
    for (want, f) in cases {
        let mut r = ok();
        f(&mut r);
        match s.publish(&r, "owner") {
            Err(Error::Bad(got)) => assert_eq!(got, want),
            other => panic!("{want}: {other:?}"),
        }
    }
    assert!(s.list("beta").unwrap().is_empty());
}
