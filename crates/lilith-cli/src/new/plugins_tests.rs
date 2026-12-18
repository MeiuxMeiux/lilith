//! Unit tests for the plugin registry (new/plugins.rs).
use super::*;

#[test]
fn requires_name_known_plugins_and_closure_orders_them_first() {
    for (id, _, req) in TABLE {
        assert!(
            req.iter().all(|r| known(r)),
            "{id} requires an unknown plugin"
        );
    }
    let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        closure(&v(&["mail", "intake"])),
        v(&["mail", "pricing", "intake"])
    );
    assert_eq!(closure(&v(&["desk", "content"])), v(&["content", "desk"]));
    assert_eq!(
        feature_line("intake"),
        "intake = [\"pricing\", \"lilithd/intake\"]\n"
    );
    assert_eq!(feature_line("feedback"), "feedback = []\n");
}

#[test]
fn every_lilithd_row_is_a_lilithd_feature() {
    let cargo = include_str!("../../../../apps/lilithd/Cargo.toml");
    let t: toml::Table = cargo.parse().expect("lilithd Cargo.toml");
    let f = t["features"].as_table().expect("features");
    for (id, _, _) in TABLE.iter().filter(|r| r.1) {
        assert!(f.contains_key(*id), "lilithd has no feature {id}");
    }
    for h in HOST {
        assert!(f.contains_key(*h), "lilithd has no host feature {h}");
    }
}

/// Reverse guard (L1-07): every lilithd feature is a plugin row, a host feature or a
/// named exception, so a new plugin feature cannot ship unknown to `lilith new`.
#[test]
fn every_lilithd_feature_is_a_row_or_a_named_exception() {
    let cargo = include_str!("../../../../apps/lilithd/Cargo.toml");
    let t: toml::Table = cargo.parse().expect("lilithd Cargo.toml");
    for id in t["features"].as_table().expect("features").keys() {
        let row = TABLE.iter().any(|r| r.0 == id && r.1);
        let named = HOST.contains(&id.as_str()) || NOT_PLUGINS.iter().any(|n| n.0 == id);
        assert!(
            row || named,
            "lilithd feature {id} has no row in new/plugins.rs"
        );
    }
    assert_eq!(requires("crew"), ["runs"]);
    assert_eq!(
        feature_line("crew"),
        "crew = [\"runs\", \"lilithd/crew\"]\n"
    );
}
