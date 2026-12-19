//! HEARTH-08 folder backup target on the live app (`--features backups`): the owner, after
//! a step-up, points runs at a local folder (USB, second disk); the sealed object lands
//! under `<folder>/lilith-backups`, not the bucket; the drill restores it into a NEW file;
//! bad folders are refused with a reason; `{folder: null}` goes back to the bucket.
#![cfg(feature = "backups")]

use crate::rig;

use age::secrecy::ExposeSecret;
use rig::{parse, rig};
use serde_json::json;

#[tokio::test]
async fn owner_points_backups_at_a_folder_runs_and_drills_from_it() {
    let r = rig();
    r.booted.state.plugins.enable("backups").unwrap();
    let owner = r.owner();
    let usb = tempfile::tempdir().unwrap();
    let to = |f: Option<&str>| json!({ "folder": f }).to_string();
    let usb_s = usb.path().to_str().unwrap().to_string();

    let (c, _, t) = r
        .call(
            "POST",
            "/p/backups/target",
            Some(&owner),
            true,
            Some(&to(Some(&usb_s))),
        )
        .await;
    assert_eq!((c, parse(&t)["error"].clone()), (403, "step_up".into()));
    let up = r.step_up(&owner);
    let db_dir = r.dir.path().join("data/db");
    for bad in ["relative/dir", db_dir.to_str().unwrap()] {
        let (c, _, t) = r
            .call(
                "POST",
                "/p/backups/target",
                Some(&up),
                true,
                Some(&to(Some(bad))),
            )
            .await;
        assert_eq!(
            (c, parse(&t)["error"].clone()),
            (400, "bad_folder".into()),
            "{bad}"
        );
    }

    #[expect(
        deprecated,
        reason = "backups keep classic x25519 owner keys (REL-24b)"
    )]
    let id = age::x25519::Identity::generate();
    let key = json!({ "identity": id.to_string().expose_secret() }).to_string();
    let (c, _, t) = r
        .call("POST", "/p/backups/key", Some(&up), true, Some(&key))
        .await;
    assert_eq!(c, 200, "{t}");
    let (c, _, t) = r
        .call(
            "POST",
            "/p/backups/target",
            Some(&up),
            true,
            Some(&to(Some(&usb_s))),
        )
        .await;
    assert_eq!(c, 200, "{t}");
    let root = usb.path().canonicalize().unwrap().join("lilith-backups");
    assert_eq!(parse(&t)["path"], root.display().to_string());

    let (c, _, t) = r
        .call("POST", "/p/backups/run", Some(&up), true, None)
        .await;
    assert_eq!(c, 200, "{t}");
    let obj = parse(&t)["object_key"].as_str().unwrap().to_string();
    assert!(root.join(&obj).is_file(), "sealed object in the folder");
    let bucket = r.dir.path().join("data/backups/bucket").join(&obj);
    assert!(!bucket.exists(), "bucket got nothing");

    let (c, _, t) = r
        .call("POST", "/p/backups/drill", Some(&up), true, None)
        .await;
    assert_eq!((c, parse(&t)["ok"].clone()), (200, true.into()), "{t}");
    let restored = std::path::PathBuf::from(parse(&t)["path"].as_str().unwrap());
    assert!(restored.is_file() && root.join(&obj).is_file(), "both kept");

    let (_, _, t) = r
        .call("GET", "/p/backups/status", Some(&owner), false, None)
        .await;
    assert_eq!(parse(&t)["target"]["kind"], "folder");
    let (c, _, t) = r
        .call(
            "POST",
            "/p/backups/target",
            Some(&up),
            true,
            Some(&to(None)),
        )
        .await;
    assert_eq!(
        (c, parse(&t)["kind"].clone()),
        (200, "bucket".into()),
        "{t}"
    );
    let (n,): (i64,) = r
        .booted
        .state
        .store
        .read(|c| {
            c.one(
                "SELECT COUNT(*) FROM audit_log WHERE action = 'backups.target'",
                [],
            )
        })
        .unwrap();
    assert_eq!(n, 2, "both target changes audited");
}
