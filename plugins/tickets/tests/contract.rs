//! The plugin contract every lilith plugin runs: manifest valid, migrations additive,
//! tables prefixed `tickets_`, disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

#[test]
fn passes_the_plugin_contract() {
    let failures = contract::run(
        Arc::new(lilith_plugin_tickets::Tickets::default()),
        &["/ping"],
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
