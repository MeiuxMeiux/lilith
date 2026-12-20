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

/// L1-07 step 4: docs/KITS.md lists every registry row (id, lilithd feature, requires) in
/// TABLE's order, and nothing else, so the doc cannot drift from `new/plugins.rs`.
#[test]
fn kits_doc_lists_every_registry_row() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(root.join("src/new/plugins.rs")).expect("plugins.rs");
    let table = src
        .split("pub const TABLE")
        .nth(1)
        .expect("TABLE")
        .split("];")
        .next();
    let rows: Vec<String> = table
        .expect("TABLE end")
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("(\"")?
                .strip_suffix("),")
                .map(str::to_owned)
        })
        .map(|r| {
            let (id, rest) = r.split_once("\", ").expect("id");
            let (on, req) = rest.split_once(", &[").expect("requires");
            let req = req.trim_end_matches(']').replace(['"', ' '], "");
            let req = if req.is_empty() { "-".into() } else { req };
            let on = if on == "true" { "yes" } else { "no" };
            format!("| {id} | {on} | {req} |")
        })
        .collect();
    assert!(rows.len() > 30, "parsed {} rows", rows.len());
    let doc = std::fs::read_to_string(root.join("../../docs/KITS.md")).expect("KITS.md");
    let sec = doc
        .split("## Plugin ids")
        .nth(1)
        .expect("Plugin ids section");
    let sec = sec.split("\n## ").next().expect("section");
    let listed: Vec<&str> = sec
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| id "))
        .collect();
    assert_eq!(
        listed, rows,
        "docs/KITS.md Plugin ids vs new/plugins.rs TABLE"
    );
}
