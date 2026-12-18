//! BETA-REL-01b without `--features releases`: the admin paths route but answer 404
//! `releases_off`, and `/p/releases` is not mounted.
#![cfg(not(feature = "releases"))]

use crate::rig;

#[tokio::test]
async fn admin_paths_404_and_no_plugin_routes() {
    let r = rig::rig();
    let owner = r.owner();
    for (m, url) in [
        ("GET", "/admin/api/releases"),
        ("POST", "/admin/api/releases/publish"),
        ("POST", "/admin/api/releases/codes/abcd1234/revoke"),
    ] {
        let (code, _, body) = r.call(m, url, Some(&owner), true, Some("{}")).await;
        assert_eq!(code, 404, "{m} {url}");
        assert!(body.contains("releases_off"), "{body}");
    }
    assert!(!r
        .booted
        .state
        .plugins
        .ids()
        .iter()
        .any(|id| id == "releases"));
    let (code, _, _) = r.call("GET", "/p/releases", None, false, None).await;
    assert_eq!(code, 404);
}
