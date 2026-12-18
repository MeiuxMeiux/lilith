mod rig;

use lilith_update::rollout::{bucket, in_rollout};
use lilith_update::{Error, Version};
use rig::manifest;

#[test]
fn newer_version_is_offered_with_its_asset() {
    let o = manifest("v1.2.0")
        .offer("v1.1.9", "linux", "x86_64")
        .unwrap();
    assert_eq!(o.version.to_string(), "v1.2.0");
    assert_eq!(o.asset.size, 1234);
}

#[test]
fn rollback_and_reinstall_are_refused() {
    let m = manifest("v1.2.0");
    assert_eq!(m.offer("v1.2.0", "linux", "x86_64"), Err(Error::NotNewer));
    assert_eq!(m.offer("v1.3.0", "linux", "x86_64"), Err(Error::NotNewer));
    assert_eq!(m.offer("v1.10.0", "linux", "x86_64"), Err(Error::NotNewer));
    assert_eq!(
        manifest("v1.2.0-rc1").offer("v1.2.0", "linux", "x86_64"),
        Err(Error::NotNewer)
    );
}

#[test]
fn min_from_sends_old_installs_to_a_manual_install() {
    let mut m = manifest("v2.0.0");
    m.min_from = Some("v1.5.0".into());
    assert_eq!(
        m.offer("v1.4.9", "linux", "x86_64"),
        Err(Error::BelowMinFrom("v1.5.0".into()))
    );
    assert!(m.offer("v1.5.0", "linux", "x86_64").is_ok());
}

#[test]
fn missing_or_malformed_asset_is_refused() {
    let mut m = manifest("v1.2.0");
    assert_eq!(m.offer("v1.0.0", "windows", "x86_64"), Err(Error::NoAsset));
    m.assets[0].url = "http://dl.nocturne.example/x".into();
    assert_eq!(m.offer("v1.0.0", "linux", "x86_64"), Err(Error::NoAsset));
}

#[test]
fn versions_order_prerelease_first() {
    let p = |s| Version::parse(s).unwrap();
    assert!(p("v1.2.0-rc1") < p("v1.2.0"));
    assert!(p("v1.9.9") < p("v1.10.0"));
    for bad in ["1.2.3", "v1.2", "v1.2.3-", "v1.2.x", "v1..3", "v1.2.3-a/b"] {
        assert_eq!(Version::parse(bad), Err(Error::BadVersion), "{bad}");
    }
}

/// Semver precedence for pre-release tags: a string compare would put rc.10 below rc.9
/// and refuse a real upgrade as NotNewer.
#[test]
fn prerelease_parts_compare_like_semver() {
    let p = |s| Version::parse(s).unwrap();
    let chain = [
        "v1.0.0-alpha",
        "v1.0.0-alpha.1",
        "v1.0.0-alpha.beta",
        "v1.0.0-beta",
        "v1.0.0-beta.2",
        "v1.0.0-beta.11",
        "v1.0.0-rc.1",
        "v1.0.0",
    ];
    for w in chain.windows(2) {
        assert!(p(w[0]) < p(w[1]), "{} < {}", w[0], w[1]);
    }
    assert!(p("v1.0.0-rc.9") < p("v1.0.0-rc.10"));
    assert!(p("v1.0.0-rc.2") < p("v1.0.0-rc.a"));
    assert!(manifest("v1.0.0-rc.10")
        .offer("v1.0.0-rc.9", "linux", "x86_64")
        .is_ok());
    assert_eq!(p("v01.2.3"), p("v1.2.3"));
    for bad in ["v1.2.3-rc..1", "v1.2.3-rc.", "v1.2.3-.rc", "v1.2.3-rc.01"] {
        assert_eq!(Version::parse(bad), Err(Error::BadVersion), "{bad}");
    }
    assert!(Version::parse("v1.2.3-rc.0").is_ok());
    assert!(Version::parse("v1.2.3-rc01").is_ok());
}

#[test]
fn rollout_is_stable_and_roughly_proportional() {
    assert_eq!(bucket("install-a", "v1.2.0"), bucket("install-a", "v1.2.0"));
    let ids: Vec<String> = (0..1000).map(|i| format!("install-{i}")).collect();
    let n = ids.iter().filter(|id| in_rollout(id, "v1.2.0", 25)).count();
    assert!((180..320).contains(&n), "25% of 1000 landed {n}");
    assert!(!ids.iter().any(|id| in_rollout(id, "v1.2.0", 0)));
    assert!(ids.iter().all(|id| in_rollout(id, "v1.2.0", 100)));
}
