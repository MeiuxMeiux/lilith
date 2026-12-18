//! A1-05: the Readiness switch "Take bookings" is the only writer of the runs plugin's
//! `booking_enabled`. Registered here on the app's readiness handle (with `crew` it needs
//! `crew.adults`; a product's readiness.toml may also list it); set at boot from the saved
//! switch and again on every switch change (`wire::readiness` calls `follow`). The runs config route refuses the key.

use lilith_plugin_runs::Runs;
use lilith_store::Store;

use crate::wire::readiness::Readiness;

pub const SWITCH: &str = "booking.enabled";

/// The switch changed: runs takes bookings exactly when it is on.
pub fn follow(store: &Store, on: bool) -> Result<(), String> {
    super::service(store)?
        .set_booking(on)
        .map_err(|e| e.to_string())
}

/// Register the switch and set the service's booking flag from its saved state (off when
/// never set or unreadable).
pub fn synced(store: &Store, rd: &Readiness, r: Runs) -> Runs {
    let needs: &[&str] = if cfg!(feature = "crew") {
        &["crew.adults"]
    } else {
        &[]
    };
    rd.switch(SWITCH, "Take bookings", needs);
    let on = crate::wire::readiness::core::store::get_in(store, SWITCH).is_ok_and(|s| s.on);
    if let Err(e) = r.set_booking(on) {
        tracing::warn!(error = %e, "runs: booking flag not synced to the switch");
    }
    r
}
