//! BETA-REL-01b publish reads only inside <data>/releases/inbox: traversal, absolute paths,
//! symlink escapes, directories and missing files are refused, nothing is published.
#![cfg(feature = "releases")]

mod releases_kit;

use releases_kit::{actions, call, drop_in, post, release, rig};

const BASE: &str = "/admin/api/releases";

#[tokio::test]
async fn publish_reads_only_inside_the_inbox() {
    let (r, owner) = rig();
    let data = r.dir.path().join("data");
    std::fs::write(data.join("outside.bin"), b"not a release").unwrap();
    drop_in(&r, "ok.bin", b"fine");
    let inbox = data.join("releases/inbox");
    std::os::unix::fs::symlink(data.join("outside.bin"), inbox.join("link.bin")).unwrap();
    std::os::unix::fs::symlink(&data, inbox.join("up")).unwrap();
    let bad = [
        "../outside.bin",
        "/etc/hostname",
        "./ok.bin",
        "link.bin",
        "up/outside.bin",
        "",
        "missing.bin",
        "sub",
    ];
    std::fs::create_dir_all(inbox.join("sub")).unwrap();
    for (i, path) in bad.iter().enumerate() {
        let (code, v) = post(
            &r,
            "publish",
            &owner,
            Some(release(&format!("0.0.{i}"), path)),
        )
        .await;
        assert_eq!((code, v["error"].as_str()), (422, Some("path")), "{path}");
    }
    let (code, list) = call(&r, "GET", BASE, &owner, None).await;
    assert_eq!(code, 200);
    assert!(list["channels"]["beta"]["releases"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!actions(&r).iter().any(|a| a == "releases.publish"));
}
