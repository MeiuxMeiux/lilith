//! [`compiled`]: every compiled-in plugin, in order (moved out of `wire/mod.rs` for its
//! line budget). Each entry sits behind its cargo feature; echo is always last.

#[allow(unused_imports)]
use super::*;
use lilith_auth::session::Sessions;
use lilith_sdk::Plugin;
use lilith_store::Store;
use std::sync::Arc;

#[allow(unused_variables)]
pub fn compiled(
    store: &Store,
    loaded: &lilith_kernel::config::Loaded,
    listen: &str,
    wiring: &Wiring,
    (sessions, readiness): (&Sessions, &super::readiness::Readiness),
    ledger: &Arc<lilith_ledger::StoreLedger>,
    index: &Index,
) -> Vec<Arc<dyn Plugin>> {
    vec![
        #[cfg(feature = "content")]
        content::plugin(store, loaded, listen, index),
        #[cfg(feature = "roadmap")]
        roadmap::plugin(store),
        #[cfg(feature = "curtain")]
        curtain::plugin(store, sessions),
        #[cfg(feature = "events")]
        events::plugin(store, sessions, loaded),
        #[cfg(feature = "mail")]
        mail::plugin(wiring, store, loaded, listen, sessions, ledger),
        #[cfg(feature = "licensing")]
        licensing::plugin(store, sessions, wiring),
        #[cfg(feature = "community")]
        community::plugin(store, sessions),
        #[cfg(feature = "desk")]
        desk::plugin(store, sessions, index),
        #[cfg(feature = "pricing")]
        pricing::plugin(store, sessions),
        #[cfg(feature = "credits")]
        credits::plugin(store, sessions),
        #[cfg(feature = "commerce")]
        commerce::plugin(store, sessions, wiring, loaded, listen),
        #[cfg(feature = "intake")]
        intake::plugin(store, sessions, wiring),
        #[cfg(feature = "calendar")]
        calendar::plugin(store, loaded, wiring),
        #[cfg(feature = "sms")]
        sms::plugin(store, sessions, wiring, ledger, (loaded, listen)),
        #[cfg(feature = "tickets")]
        tickets_gate::tickets::plugin(store, sessions, loaded, listen),
        #[cfg(feature = "backups")]
        backups::plugin(store, sessions, wiring, loaded),
        #[cfg(feature = "telemetry")]
        telemetry::plugin(store),
        #[cfg(feature = "changelog")]
        changelog::plugin(store),
        #[cfg(feature = "coin")]
        coin::plugin(store, sessions, wiring),
        #[cfg(feature = "visits")]
        visits::plugin(store, sessions),
        #[cfg(feature = "funnels")]
        funnels::plugin(store, sessions, wiring, loaded, listen), // F8-07
        #[cfg(feature = "waivers")]
        waivers::plugin(store, sessions, loaded),
        #[cfg(feature = "household")]
        household::plugin(store, sessions, loaded, wiring),
        #[cfg(feature = "runs")]
        runs_day::plugin(store, (sessions, readiness), loaded, wiring), // DD-08W: runs + day-of routes
        #[cfg(feature = "crew")]
        crew::plugin(store, sessions, readiness),
        #[cfg(feature = "media")]
        media::plugin(store, sessions, loaded),
        #[cfg(feature = "dantalion")]
        dantalion::plugin(store, sessions, ledger.clone()),
        #[cfg(feature = "releases")]
        crate::releases::wired::plugin(store, loaded.data.root()),
        #[cfg(feature = "channels")]
        channels::plugin(store, wiring),
        #[cfg(feature = "genart")]
        Arc::new(genart::Genart), // G9-MOUNT: no routes of its own; admin API in genart_routes
        echo::plugin(store, loaded, sessions),
    ]
}
