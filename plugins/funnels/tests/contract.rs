//! The plugin contract every lilith plugin runs: manifest valid, migrations additive,
//! tables prefixed `funnels_`, disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

#[test]
fn passes_the_plugin_contract() {
    let failures = contract::run(Arc::new(lilith_plugin_funnels::Funnels), &["/ping"]);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// L1-10: the plugin declares its panel, and the `[[nav]]` entry of the same id names
/// the shell tag; without `panels()` the admin catalog never lists Funnels.
#[test]
fn declares_the_funnels_panel_with_its_nav_tag() {
    use lilith_sdk::Plugin;
    let p = lilith_plugin_funnels::Funnels;
    let ids: Vec<String> = p.panels().into_iter().map(|x| x.id).collect();
    assert_eq!(ids, ["funnels"]);
    let (m, _) = lilith_sdk::Manifest::parse(p.manifest()).unwrap();
    let nav = m.nav.iter().find(|n| n.id == "funnels").expect("nav entry");
    assert_eq!(nav.tag.as_deref(), Some("li-admin-funnels"));
}
