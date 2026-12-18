//! Post-release HEAD check against recorded fixtures (replay egress, no network).
mod rig;

use std::path::PathBuf;
use std::sync::Arc;

use lilith_egress::{Capability, Egress, Registry, ZeroCap};
use lilith_update::head::{all_ok, check, CAPABILITY};
use rig::{asset, manifest};

const BASE: &str = "https://dl.nocturne.example/v1.2.0/";

fn egress() -> Egress {
    let reg = Registry::new().with(Capability::new(CAPABILITY, &["dl.nocturne.example"]));
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    Egress::replay(reg, Arc::new(ZeroCap), dir)
}

#[tokio::test]
async fn good_download_passes() {
    let mut m = manifest("v1.2.0");
    m.assets = vec![asset(&format!("{BASE}nocturne-linux.AppImage"), 1234)];
    let heads = check(&egress(), &m).await;
    assert_eq!(heads[0].status, 200);
    assert!(all_ok(&heads), "{heads:?}");
}

#[tokio::test]
async fn forbidden_wrong_size_and_off_list_hosts_are_flagged() {
    let mut m = manifest("v1.2.0");
    m.assets = vec![
        asset(&format!("{BASE}nocturne-linux.AppImage"), 1234),
        asset(&format!("{BASE}nocturne-setup.exe"), 10),
        asset(&format!("{BASE}nocturne.dmg"), 1234),
        asset("https://old-bucket.nocturne.example/nocturne.dmg", 1234),
    ];
    let heads = check(&egress(), &m).await;
    assert!(!all_ok(&heads));
    assert_eq!(heads[0].problem, None);
    assert_eq!(
        (heads[1].status, heads[1].problem.as_deref()),
        (403, Some("status 403"))
    );
    assert_eq!(
        heads[2].problem.as_deref(),
        Some("size 99, manifest says 1234")
    );
    assert_eq!(
        heads[3].status, 0,
        "host not on the update allowlist: refused before the wire"
    );
}

#[tokio::test]
async fn empty_manifest_is_not_ok() {
    let mut m = manifest("v1.2.0");
    m.assets.clear();
    assert!(!all_ok(&check(&egress(), &m).await));
}
