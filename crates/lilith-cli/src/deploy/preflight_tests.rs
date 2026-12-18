//! Unit test for preflight with a faked owner (a root-owned file without sudo).
use super::*;

#[test]
fn a_root_owned_file_is_caught() {
    let d = tempfile::tempdir().expect("tmp");
    fs::create_dir(d.path().join("data")).expect("mkdir");
    fs::write(d.path().join("data/app.cfg"), b"x").expect("write");
    let me = my_uid();
    let fake = |p: &Path, m: &fs::Metadata| {
        if p.ends_with("data/app.cfg") {
            0
        } else {
            m.uid()
        }
    };
    let checks = run(d.path(), None, me, &fake);
    let own = checks.iter().find(|c| c.id == "ownership").expect("row");
    assert_eq!(own.status, "fail", "{own:?}");
    assert!(own.detail.contains("app.cfg (uid 0)"), "{}", own.detail);
    let ok = run(d.path(), None, me, &real_owner);
    assert!(ok.iter().all(|c| c.status == "pass"), "{ok:?}");
}
