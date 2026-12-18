//! The plugin contract every lilith plugin runs: manifest valid, migrations additive,
//! objects prefixed `intake_`, disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

#[test]
fn passes_the_plugin_contract() {
    let failures = contract::run(Arc::new(lilith_plugin_intake::IntakePlugin), &["/ping"]);
    assert!(failures.is_empty(), "{failures:#?}");
}
