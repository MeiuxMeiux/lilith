//! BETA-E2E-02a backups on the live app (`--features backups`): owner-only (editor 403
//! `owner_only`), writes need a fresh step-up (403 `step_up`), and a restore drill writes
//! a NEW file under `<data>/backups/drills` whose path is printed, while the live
//! database stays where it was, untouched by the drill.
#![cfg(feature = "backups")]

use crate::rig;

use age::secrecy::ExposeSecret;
use rig::{parse, rig};

#[tokio::test]
async fn owner_step_up_key_run_drill_writes_a_new_file_and_keeps_live() {
    let r = rig();
    r.booted.state.plugins.enable("backups").unwrap();
    let owner = r.owner();
    let editor = r.editor(&owner);
    let live = r.dir.path().join("data/db/lilith.sqlite");
    assert!(live.is_file(), "live db at {}", live.display());

    let (c, _, t) = r
        .call("GET", "/p/backups/status", Some(&editor), false, None)
        .await;
    assert_eq!((c, parse(&t)["error"].clone()), (403, "owner_only".into()));
    let (c, _, t) = r
        .call("GET", "/p/backups/status", Some(&owner), false, None)
        .await;
    assert_eq!(c, 200, "{t}");
    assert!(parse(&t)["key"].is_null());

    // Classic x25519 owner key: deprecated in age 0.13 for new keys, still what backups seal to.
    #[expect(
        deprecated,
        reason = "backups keep classic x25519 owner keys (REL-24b)"
    )]
    let id = age::x25519::Identity::generate();
    let secret = id.to_string().expose_secret().to_string();
    let body = serde_json::json!({ "identity": secret }).to_string();
    for url in ["/p/backups/key", "/p/backups/run", "/p/backups/drill"] {
        let b = (url == "/p/backups/key").then_some(body.as_str());
        let (c, _, t) = r.call("POST", url, Some(&owner), true, b).await;
        assert_eq!(
            (c, parse(&t)["error"].clone()),
            (403, "step_up".into()),
            "{url}"
        );
    }
    let up = r.step_up(&owner);
    let (c, _, t) = r
        .call("POST", "/p/backups/run", Some(&up), true, None)
        .await;
    assert_eq!((c, parse(&t)["error"].clone()), (409, "no_key".into()));
    let (c, _, t) = r
        .call("POST", "/p/backups/key", Some(&up), true, Some(&body))
        .await;
    assert_eq!(c, 200, "{t}");
    let key = parse(&t);
    assert_eq!(key["recipient"], id.to_public().to_string());
    assert!(!t.contains(&secret[15..]), "secret echoed");

    let (c, _, t) = r
        .call("POST", "/p/backups/run", Some(&up), true, None)
        .await;
    assert_eq!(c, 200, "{t}");
    let live_before = std::fs::metadata(&live).unwrap().len();
    let (c, _, t) = r
        .call("POST", "/p/backups/drill", Some(&up), true, None)
        .await;
    assert_eq!(c, 200, "{t}");
    let d = parse(&t);
    assert_eq!(d["ok"], true, "{t}");
    let path = std::path::PathBuf::from(d["path"].as_str().unwrap());
    let drills = r
        .dir
        .path()
        .join("data/backups/drills")
        .canonicalize()
        .unwrap();
    assert!(
        path.canonicalize().unwrap().starts_with(&drills),
        "{}",
        path.display()
    );
    assert_ne!(path.canonicalize().unwrap(), live.canonicalize().unwrap());
    assert!(path.is_file() && live.is_file(), "both files kept");
    assert!(std::fs::metadata(&live).unwrap().len() >= live_before);

    let (_, _, t) = r
        .call("GET", "/p/backups/status", Some(&owner), false, None)
        .await;
    let s = parse(&t);
    assert_eq!(s["key"]["last4"], key["last4"]);
    assert_eq!(s["drills"][0]["path"], d["path"]);
    let (n,): (i64,) = r
        .booted
        .state
        .store
        .read(|c| {
            c.one(
                "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'backups.%'",
                [],
            )
        })
        .unwrap();
    assert_eq!(n, 3, "key + run + drill audited");
}
