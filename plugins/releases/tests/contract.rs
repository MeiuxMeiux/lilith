//! The plugin contract every lilith plugin runs: manifest valid, migrations additive,
//! tables prefixed `releases_`, disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

#[test]
fn passes_the_plugin_contract() {
    let failures = contract::run(
        Arc::new(lilith_plugin_releases::Releases::default()),
        &["/ping"],
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
