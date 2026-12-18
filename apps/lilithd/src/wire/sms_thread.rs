//! MSG-03c: a verified inbound text joins its booking's reply thread. The sms plugin hands
//! the host each text after STOP/START landed; intake matches the carrier number against
//! the newest live request that typed it ([`Intake::thread_inbound`]). A carrier keyword
//! stays in the consent log only; a stranger, a disabled or uncompiled intake keeps nothing.
use lilith_plugin_sms::Inbound;
use lilith_store::Store;

use crate::wire::Wiring;

/// Thread `m` into intake when intake is compiled and enabled; `Err` is the hook outcome.
pub fn inbound(store: &Store, wiring: &Wiring, m: &Inbound) -> Result<(), String> {
    if m.keyword.is_some() {
        return Ok(());
    }
    #[cfg(feature = "intake")]
    {
        let on = wiring
            .get()
            .map(|(p, _)| p.is_enabled(crate::wire::intake::ID));
        if matches!(on, Ok(Ok(true))) {
            let none: lilith_plugin_intake::Settings = std::sync::Arc::new(|| None);
            let intake = lilith_plugin_intake::Intake::new(store.clone(), none);
            intake
                .thread_inbound(&m.from, &m.body)
                .map_err(|e| e.to_string())?;
        }
    }
    #[cfg(not(feature = "intake"))]
    let _ = (store, wiring);
    Ok(())
}
