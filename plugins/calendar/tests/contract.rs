//! The plugin contract: manifest valid, migrations additive, objects prefixed
//! `calendar_`, disabled = inert. Suite: lilith-sdk tests/contract.

#[path = "../../../crates/lilith-sdk/tests/contract/mod.rs"]
mod contract;

use std::sync::Arc;

#[test]
fn passes_the_plugin_contract() {
    let failures = contract::run(Arc::new(lilith_plugin_calendar::CalendarPlugin), &["/ping"]);
    assert!(failures.is_empty(), "{failures:#?}");
}
