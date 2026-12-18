//! REL-09 passkey-only, in code: a build without feature `passphrase` (the default) mounts
//! no passphrase route at all (every method 404, never 405: no router matched), lists none
//! in `perms::table()`, and `ways-in` says the fallback is not available.

#[cfg(not(feature = "passphrase"))]
use std::collections::BTreeSet;

/// The scanner reads source text, so it still sees the feature-gated passphrase routes;
/// a build without the feature drops exactly those rows before comparing to the table.
#[cfg(not(feature = "passphrase"))]
pub fn unmounted_without_the_feature(
    mut mounted: BTreeSet<(String, String)>,
) -> BTreeSet<(String, String)> {
    for (m, p) in rows() {
        assert!(
            mounted.remove(&(m.clone(), p.clone())),
            "scanner lost {m} {p}"
        );
    }
    mounted
}

#[cfg(not(feature = "passphrase"))]
fn rows() -> Vec<(String, String)> {
    let row = |l: &str| {
        let mut it = l.splitn(3, ' ');
        (
            it.next().unwrap().to_string(),
            it.next().unwrap().to_string(),
        )
    };
    lilithd::hecate::PASSPHRASE_ROUTES
        .lines()
        .map(row)
        .collect()
}

#[cfg(not(feature = "passphrase"))]
#[tokio::test]
async fn a_default_build_mounts_no_passphrase_route() {
    let r = crate::rig::rig();
    let o = r.owner();
    let up = r.step_up(&o);
    let listed = lilithd::perms::table();
    let body = r#"{"user":"nocturne","passphrase":"nocturne correct horse battery"}"#;
    for (_, p) in rows() {
        assert!(!listed.iter().any(|(_, lp, _)| *lp == p), "{p} listed");
        for m in ["GET", "POST", "PUT", "DELETE", "PATCH"] {
            for who in [None, Some(&up)] {
                let (code, _, text) = r.call(m, &p, who, true, Some(body)).await;
                assert_eq!(code, 404, "{m} {p} is mounted: {text}");
            }
        }
    }
    let (code, _, text) = r
        .call("GET", "/admin/api/account/ways-in", Some(&o), false, None)
        .await;
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(code, 200, "{text}");
    assert_eq!(v["policy"]["available"], false, "{text}");
    assert_eq!(v["policy"]["on"], false, "{text}");
}
