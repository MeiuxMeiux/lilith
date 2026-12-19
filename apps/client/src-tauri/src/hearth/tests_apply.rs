//! HEARTH-09d: which lilithd runs, the tray's release rows, and update / roll back as the
//! tray runs them (stop -> snapshot or restore -> switch -> start), logged to hearth.log.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::apply::{lilithd, pending, Site, LOG};
use super::tray::{self, release, rows};
use super::versions::{self, exe, install, switch};
use super::Status;

fn daemon(t: &Path, name: &str) -> PathBuf {
    let p = t.join(name);
    std::fs::write(&p, name).unwrap();
    p
}

fn sql(db: &Path, q: &str) {
    Connection::open(db).unwrap().execute_batch(q).unwrap();
}

fn count(db: &Path) -> i64 {
    let c = Connection::open(db).unwrap();
    c.query_row("SELECT count(*) FROM nocturne_posts", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn lilithd_comes_from_the_current_release_else_beside_the_app() {
    let t = tempfile::tempdir().unwrap();
    let (root, beside) = (t.path().join("profile"), t.path().join("app"));
    std::fs::create_dir_all(&root).unwrap();
    let plain = beside.join(format!("lilithd{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(lilithd(&root, &beside), plain, "no hearth.version");
    install(&root, "v1.2.0", &[]).unwrap();
    switch(&root, "v1.2.0").unwrap();
    assert_eq!(lilithd(&root, &beside), plain, "release without lilithd");
    let d = daemon(t.path(), "d2");
    install(&root, "v1.3.0", &[("lilithd", &d)]).unwrap();
    assert_eq!(pending(&root).as_deref(), Some("v1.3.0"));
    switch(&root, "v1.3.0").unwrap();
    assert_eq!(lilithd(&root, &beside), exe(&root, "v1.3.0", "lilithd"));
    assert_eq!(pending(&root), None, "nothing newer");
}

#[test]
fn release_rows_sit_above_pause_and_hide_while_paused() {
    let ids = |r: Vec<tray::Row>| r.into_iter().map(|(i, l, _)| (i, l)).collect::<Vec<_>>();
    let st = Status::default();
    let plain = ids(release(rows(&st, false, false), None, None));
    assert_eq!(
        plain,
        ids(rows(&st, false, false)),
        "no rows without a release"
    );
    let both = ids(release(
        rows(&st, false, false),
        Some("v1.2.0"),
        Some("v1.4.0"),
    ));
    let at = both.iter().position(|(i, _)| *i == tray::PAUSE).unwrap();
    assert_eq!(both[at - 2], (tray::UPDATE, "Update to v1.4.0".into()));
    assert_eq!(both[at - 1], (tray::ROLLBACK, "Roll back to v1.2.0".into()));
    let paused = ids(release(
        rows(&st, true, false),
        Some("v1.2.0"),
        Some("v1.4.0"),
    ));
    assert!(!paused
        .iter()
        .any(|(i, _)| *i == tray::ROLLBACK || *i == tray::UPDATE));
}

#[test]
fn update_and_roll_back_stop_switch_start_and_log() {
    let t = tempfile::tempdir().unwrap();
    let (root, beside, logs) = (t.path(), t.path().join("app"), t.path().join("logs"));
    let db = t.path().join("lilith.sqlite");
    let (d2, d3) = (daemon(root, "d2"), daemon(root, "d3"));
    install(root, "v1.2.0", &[("lilithd", &d2)]).unwrap();
    switch(root, "v1.2.0").unwrap();
    install(root, "v1.3.0", &[("lilithd", &d3)]).unwrap();
    sql(
        &db,
        "CREATE TABLE _migrations (plugin TEXT, version INTEGER, checksum TEXT);
        INSERT INTO _migrations VALUES ('nocturne', 1, 'a');
        CREATE TABLE nocturne_posts (title TEXT); INSERT INTO nocturne_posts VALUES ('a');",
    );
    let s = Site {
        root,
        db: &db,
        logs: &logs,
        beside: &beside,
    };
    let seen = RefCell::new(Vec::<String>::new());
    let stop = || seen.borrow_mut().push("stop".into());
    let start = |p: PathBuf| seen.borrow_mut().push(format!("start {}", p.display()));
    assert!(s.update("v9.0.0", stop, start).is_err());
    assert!(
        seen.borrow().is_empty(),
        "not installed: lilithd left alone"
    );
    let st = s.update("v1.3.0", stop, start).unwrap();
    assert_eq!(st.previous.as_deref(), Some("v1.2.0"));
    let new = exe(root, "v1.3.0", "lilithd");
    assert_eq!(
        *seen.borrow(),
        ["stop".to_string(), format!("start {}", new.display())]
    );
    sql(
        &db,
        "INSERT INTO _migrations VALUES ('nocturne', 2, 'b');
        INSERT INTO nocturne_posts VALUES ('b');",
    );
    let r = s.roll_back(stop, start).unwrap();
    assert_eq!(r.state.current, "v1.2.0");
    assert_eq!(
        seen.borrow().last().unwrap(),
        &format!("start {}", exe(root, "v1.2.0", "lilithd").display())
    );
    assert_eq!(
        (count(&db), count(r.kept.as_ref().unwrap())),
        (1, 2),
        "newer data kept aside"
    );
    let log = std::fs::read_to_string(logs.join(LOG)).unwrap();
    let snap = r.restored.unwrap();
    for want in ["snapshot ", "update to v1.3.0", "roll back to v1.2.0"] {
        assert!(log.contains(want), "{want} in {log}");
    }
    assert!(log.contains(&snap.display().to_string()) && snap.is_file());
    assert!(
        s.roll_back(stop, start).is_ok(),
        "rolls forward to v1.3.0 again"
    );
    assert_eq!(versions::read(root).unwrap().unwrap().current, "v1.3.0");
}
