//! The plugin contract every lilith plugin runs: manifest valid, migrations additive,
//! tables prefixed `events_`, disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

#[test]
fn passes_the_plugin_contract() {
    let plugin = lilith_plugin_events::EventsWeb::default();
    let failures = contract::run(Arc::new(plugin), &["/ping"]);
    assert!(failures.is_empty(), "{failures:#?}");
}
