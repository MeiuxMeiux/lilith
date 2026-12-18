//! BURN-LILITH-L1-06: `GET /p/sms/admin/credentials` as lilithd answers it: the settings
//! [`Plan`], the vault's metadata for [`BASIC`] (fingerprint and last four, never the value)
//! and the `sms:send` month cap from the ledger. Reads only: nothing is sent or written.
use lilith_ledger::{Period, StoreLedger};
use lilith_plugin_sms::{CredStatus, KeyMeta, SCOPE};

use super::creds::{plan, Mode, Plan, BASIC};
use super::Wiring;

/// The panel's view of `plan`, the key's metadata and the cap.
pub fn status(plan: &Plan, key: Option<KeyMeta>, cap_micros: u64) -> CredStatus {
    let mode = match plan.mode {
        Mode::Off => "off",
        Mode::House => "house",
        Mode::Byo => "byo",
    };
    CredStatus {
        mode,
        ready: plan.ready(),
        missing: plan.missing.iter().map(|m| (*m).to_owned()).collect(),
        sender: plan.sender.clone(),
        key,
        cap_micros,
    }
}

/// The live status: settings saved now, vault metadata, the ledger's month cap (an
/// unreadable cap reads as $0, the default).
pub fn live(settings: Option<&str>, wiring: &Wiring, ledger: &StoreLedger) -> CredStatus {
    let got = wiring.get().ok();
    let meta = got.and_then(|(_, h)| h.secrets.0.meta(BASIC).ok().flatten());
    let key = meta.filter(|m| !m.fingerprint.is_empty()).map(|m| KeyMeta {
        fingerprint: m.fingerprint,
        last4: m.last4,
    });
    let cap = ledger.cap(SCOPE, Period::Month).ok().flatten().unwrap_or(0);
    status(&plan(settings, key.is_some()), key, cap)
}
