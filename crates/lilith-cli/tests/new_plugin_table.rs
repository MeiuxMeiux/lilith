//! L1-07: the booking and charter plugins are known to `lilith new`. A product listing
//! runs, crew, household and waivers gets each one's lilithd feature, and crew brings
//! runs along (crew needs runs), placed first.
mod common;
use common::new_json;

#[test]
fn charter_plugins_scaffold_with_their_lilithd_features() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("nocturne");
    let list = "runs,crew,household,waivers";
    let (code, v) = new_json(&n, &["--plugins", list]);
    assert_eq!(code, 0, "{v}");
    let toml = std::fs::read_to_string(n.join("lilith.toml")).expect("lilith.toml");
    let want = r#"plugins = ["runs", "crew", "household", "waivers"]"#;
    assert!(toml.contains(want), "{toml}");
    let cargo = std::fs::read_to_string(n.join("apps/server/Cargo.toml")).expect("server");
    for line in [
        r#"runs = ["lilithd/runs"]"#,
        r#"crew = ["runs", "lilithd/crew"]"#,
        r#"household = ["lilithd/household"]"#,
        r#"waivers = ["lilithd/waivers"]"#,
    ] {
        assert!(cargo.contains(line), "{line} missing: {cargo}");
    }
    let (code, v) = new_json(&t.path().join("crew"), &["--plugins", "crew"]);
    assert_eq!(code, 0, "{v}");
    let toml = std::fs::read_to_string(t.path().join("crew/lilith.toml")).expect("toml");
    assert!(toml.contains(r#"plugins = ["runs", "crew"]"#), "{toml}");
}
