//! HEARTH-09b: one manifest carries the Hearth bundle (tray + lilithd, tunnel optional).
mod rig;

use lilith_update::{Asset, Error, Manifest};
use rig::{asset, manifest};

fn part(name: &str, os: &str) -> Asset {
    let mut a = asset(&format!("https://dl.nocturne.example/{name}"), 10);
    a.part = name.into();
    a.os = os.into();
    a
}

fn with(parts: &[(&str, &str)]) -> Manifest {
    let mut m = manifest("v1.2.0");
    m.assets.extend(parts.iter().map(|(n, os)| part(n, os)));
    m
}

#[test]
fn bundle_takes_tray_lilithd_and_optional_tunnel() {
    let m = with(&[("tray", "linux"), ("lilithd", "linux"), ("tray", "windows")]);
    let b = m.bundle("v1.1.0", "linux", "x86_64").unwrap();
    assert_eq!(b.version.to_string(), "v1.2.0");
    assert_eq!(b.parts.len(), 2);
    assert!(b.part("tunnel").is_none());
    assert_eq!(b.part("tray").unwrap().os, "linux");
    let m = with(&[("tray", "linux"), ("lilithd", "linux"), ("tunnel", "linux")]);
    assert_eq!(
        m.bundle("v1.1.0", "linux", "x86_64").unwrap().parts.len(),
        3
    );
}

#[test]
fn missing_required_unknown_or_twice_is_refused() {
    let only_tray = with(&[("tray", "linux"), ("lilithd", "windows")]);
    assert_eq!(
        only_tray.bundle("v1.1.0", "linux", "x86_64"),
        Err(Error::NoAsset)
    );
    let odd = with(&[("tray", "linux"), ("lilithd", "linux"), ("shell", "linux")]);
    assert_eq!(
        odd.bundle("v1.1.0", "linux", "x86_64"),
        Err(Error::BadPart("shell".into()))
    );
    let twice = with(&[("tray", "linux"), ("lilithd", "linux"), ("tray", "linux")]);
    assert_eq!(
        twice.bundle("v1.1.0", "linux", "x86_64"),
        Err(Error::BadPart("tray".into()))
    );
}

#[test]
fn bundle_keeps_version_rules_and_installer_ignores_parts() {
    let m = with(&[("tray", "linux"), ("lilithd", "linux")]);
    assert_eq!(m.bundle("v1.2.0", "linux", "x86_64"), Err(Error::NotNewer));
    let mut only_parts = m.clone();
    only_parts.assets.retain(|a| !a.part.is_empty());
    // A part is never offered as the single installer.
    assert_eq!(
        only_parts.offer("v1.1.0", "linux", "x86_64"),
        Err(Error::NoAsset)
    );
    // Old manifests (no part field) still parse; a part round-trips.
    let raw = serde_json::to_string(&m).unwrap();
    let back: Manifest = serde_json::from_str(&raw).unwrap();
    assert_eq!(back, m);
    assert!(!raw.contains("\"part\":\"\""), "empty part is not written");
}
