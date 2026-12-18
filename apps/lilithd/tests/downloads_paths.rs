//! W6-02b downloads path guard: only allowlisted channels and the two published file
//! names are served, even with the switch on; `..`, encoded or absolute paths are 404.

use crate::rig;

use rig::rig;

fn publish(r: &rig::Rig) {
    let dir = r.booted.state.data.join("downloads/stable");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), "{}").unwrap();
    std::fs::write(r.booted.state.data.join("downloads/secret.json"), "{}").unwrap();
}

#[tokio::test]
async fn odd_paths_stay_dark_even_when_on() {
    let r = rig();
    publish(&r);
    let owner = r.owner();
    r.call(
        "PUT",
        "/admin/api/downloads",
        Some(&owner),
        true,
        Some(r#"{"rollout":true}"#),
    )
    .await;
    for p in [
        "/downloads/stable/other.json",
        "/downloads/stable/..%2Fsecret.json",
        "/downloads/Stable/manifest.json",
        "/downloads/beta/manifest.json",
        "/downloads/nightly/manifest.json",
        "/downloads/..%2F/manifest.json",
        "/downloads/../manifest.json",
        "/downloads/stable/..%2F..%2Flilith.toml",
        "/downloads/stable/%2E%2E",
        "/downloads/%2Fetc/passwd",
        "/downloads/stable/%2Fetc%2Fpasswd",
        "/downloads/%2E%2E/stable%2Fmanifest.json",
    ] {
        let (code, _, _) = r.call("GET", p, None, false, None).await;
        assert_eq!(code, 404, "{p}");
    }
}
