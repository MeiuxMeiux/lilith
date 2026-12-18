//! W6-07g: admin panel packages that belong to a feature-gated plugin.
//!
//! A gated plugin's routes exist only when lilithd is built with its cargo feature, so its
//! panel's calls are scanned only when this test binary has that feature too. Add a row
//! here when a new off-by-default plugin ships a `ui/admin/<pkg>` panel.

use std::collections::BTreeSet;

/// `(ui/admin package dir, lilithd cargo feature, enabled in this build)`.
const GATED: [(&str, &str, bool); 12] = [
    ("coin", "coin", cfg!(feature = "coin")),
    ("crew", "crew", cfg!(feature = "crew")),
    ("dayof", "runs", cfg!(feature = "runs")),
    ("funnels", "funnels", cfg!(feature = "funnels")),
    ("household", "household", cfg!(feature = "household")),
    ("media", "media", cfg!(feature = "media")),
    (
        "reports",
        "crew,household",
        cfg!(all(feature = "crew", feature = "household")),
    ),
    ("runs", "runs", cfg!(feature = "runs")),
    ("sms", "sms", cfg!(feature = "sms")),
    ("tickets", "tickets", cfg!(feature = "tickets")),
    ("visits", "visits", cfg!(feature = "visits")),
    ("waivers", "waivers", cfg!(feature = "waivers")),
];

/// Drop calls whose plugin id is a template (shell badges: `/p/${plugin}/admin/badge/..`
/// scans as the sample id): each plugin's own badge route is tested in its suite. REL-09:
/// without feature `passphrase` the account panel's passphrase calls are dropped too (it
/// shows them only when ways-in says `policy.available`).
pub fn fixed(calls: BTreeSet<(String, String)>) -> BTreeSet<(String, String)> {
    let templated = format!("/p/{}/", super::scan::SAMPLE);
    let phrase = lilithd::hecate::PASSPHRASE_ROUTES;
    let gated = |m: &str, p: &str| {
        !cfg!(feature = "passphrase") && phrase.lines().any(|l| l.starts_with(&format!("{m} {p} ")))
    };
    calls
        .into_iter()
        .filter(|(m, p)| !p.starts_with(&templated) && !gated(m, p))
        .collect()
}

/// `Some(feature)` when package `pkg` must be skipped in this build (its feature is off).
pub fn skipped_feature(pkg: &str) -> Option<&'static str> {
    GATED
        .iter()
        .find(|(p, _, on)| *p == pkg && !on)
        .map(|(_, f, _)| *f)
}

#[test]
fn every_gated_package_is_a_real_panel() {
    let admin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/admin");
    for (pkg, feat, _) in GATED {
        let shell = std::fs::read_to_string(admin.join("shell/src/panels.js")).unwrap();
        assert!(
            admin.join(pkg).join("src").is_dir(),
            "{pkg} ({feat}): no ui/admin/{pkg}/src"
        );
        let import = format!("import('../../{pkg}/src/index.js')");
        assert!(
            shell.contains(&import),
            "{pkg} ({feat}): shell has no lazy loader for it (shell/src/panels.js)"
        );
    }
}
