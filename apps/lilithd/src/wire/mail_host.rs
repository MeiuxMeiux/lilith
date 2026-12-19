//! Host side of plugin wiring (W1-06a): the egress registry, the egress builder, the
//! kernel `Host` and the late-bound [`Wiring`] job runners read it from.
//!
//! `Host` owns its `Vault` and `Egress` (neither is `Clone`; boot keeps its own in `Arc`s for
//! the admin API), so the host gets a second instance of each over the SAME database: the
//! vault reads the same store + master key; egress shares the one DB-backed `StoreLedger`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};

use super::hearth::Gate;
use lilith_egress::{Egress, Ledger, Registry};
use lilith_kernel::plugins::ports::{Buckets, EgressHttp, Host, StoreAudit, VaultSecrets};
use lilith_kernel::plugins::Plugins;
use lilith_store::Store;
use lilith_vault::{MasterKey, Vault};

/// Every egress capability a compiled plugin uses; paid ones reserve in the ledger.
pub fn egress_registry() -> Registry {
    let reg = Registry::new().with(super::pay_stripe::stripe_cap()); // DD-12W: free, api.stripe.com only
    #[cfg(feature = "mail")]
    let reg = {
        use lilith_egress::Capability;
        use lilith_plugin_mail::send::{CAP_BROADCAST, CAP_SEND, HOST};
        // Broadcasts are paid (1 cent per call): the $0 default cap holds them. The key
        // probe (W1-08) is a free GET whoami to the same host.
        reg.with(Capability::new(CAP_SEND, &[HOST]))
            .with(Capability::new(CAP_BROADCAST, &[HOST]).paid(1))
            .with(Capability::new(super::mail_probe::CAP_PROBE, &[HOST]))
    };
    // W4-05 IndexNow pings (POST, free, $0): nothing is sent unless `site.indexnow = true`
    // and a domain is set (the public key is a plain `site` setting, never the vault).
    #[cfg(feature = "content")]
    let reg = {
        use crate::site::indexnow::{CAP, HOST};
        reg.with(lilith_egress::Capability::new(CAP, &[HOST]))
    };
    // DS-15 ics-in: GET a secret ICS address on known calendar hosts only, 2 MB cap.
    #[cfg(feature = "calendar")]
    let reg = {
        use super::calendar::{IMPORT_HOSTS, MAX_IMPORT_BYTES};
        let cap = lilith_egress::Capability::new(lilith_plugin_calendar::CAP_IMPORT, IMPORT_HOSTS);
        reg.with(cap.max_bytes(MAX_IMPORT_BYTES))
    };
    // MSG-02 byo Twilio sends: api.twilio.com only. Free here: the plugin reserves each
    // segment on the same ledger scope first ($0 cap refuses), so no second charge.
    #[cfg(feature = "sms")]
    let reg = {
        use lilith_plugin_sms::{twilio::HOST, SCOPE};
        reg.with(lilith_egress::Capability::new(SCOPE, &[HOST]))
    };
    reg
}

/// Egress over `ledger`: replay from `fixtures` (tests) or live.
pub fn egress(fixtures: Option<&PathBuf>, ledger: Arc<dyn Ledger>) -> Result<Egress, String> {
    let reg = egress_registry();
    match fixtures {
        Some(dir) => Ok(Egress::replay(reg, ledger, dir.clone())),
        None => Egress::live(reg, ledger).map_err(|e| e.to_string()),
    }
}

/// The plugin `Host`: audit chain, vault (same store + master key as boot's), egress
/// over the shared ledger, no buckets yet.
pub fn host(
    store: &Store,
    data_root: &Path,
    fixtures: Option<&PathBuf>,
    ledger: Arc<dyn Ledger>,
) -> Result<Host, String> {
    let master = MasterKey::load_or_create(data_root)
        .map_err(|e| e.to_string())?
        .0;
    let vault = Vault::open(store.clone(), master).map_err(|e| e.to_string())?;
    Ok(Host {
        audit: StoreAudit(store.clone()),
        secrets: VaultSecrets(vault),
        egress: EgressHttp(egress(fixtures, ledger)?),
        buckets: Buckets::default(),
    })
}

/// What job runners need after boot: the plugin registry (weak: plugins hold the
/// wiring, so a strong ref would be a cycle) and the host.
#[allow(missing_debug_implementations)] // holds the vault
pub struct Attached {
    pub plugins: Weak<Plugins>,
    pub host: Host,
}

/// Fresh bot-check fields (name, value) for a public form kind; empty if not guarded.
pub type FormFn = Box<dyn Fn(&str) -> Vec<(String, String)> + Send + Sync>;

/// Late-bound wiring: handed to plugins before `Plugins::load`, attached after. `.1` (DS-14):
/// the bot-field issuer for server-rendered forms; `.2`: this boot's HEARTH-02 wizard gate.
#[derive(Clone, Default)]
pub struct Wiring(Arc<OnceLock<Attached>>, Arc<OnceLock<FormFn>>, Gate);

impl std::fmt::Debug for Wiring {
    // Never prints the host (it holds the vault).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let attached = self.0.get().is_some();
        f.debug_struct("Wiring")
            .field("attached", &attached)
            .finish()
    }
}

impl Wiring {
    /// Attach once (a second call is ignored and returns false).
    pub fn attach(&self, plugins: &Arc<Plugins>, host: Host) -> bool {
        let a = Attached {
            plugins: Arc::downgrade(plugins),
            host,
        };
        self.0.set(a).is_ok()
    }

    /// The registry and host, once attached and while the registry lives.
    pub fn get(&self) -> Result<(Arc<Plugins>, &Host), String> {
        let a = self.0.get().ok_or("plugin host not attached yet")?;
        let p = a.plugins.upgrade().ok_or("plugin registry dropped")?;
        Ok((p, &a.host))
    }

    /// HEARTH-02: this boot's wizard gate (off until main enables it for the tray).
    pub fn hearth(&self) -> &Gate {
        &self.2
    }

    /// Register the bot-field issuer once (a second call is ignored and returns false).
    pub fn bot_forms(&self, f: FormFn) -> bool {
        self.1.set(f).is_ok()
    }

    /// Fresh bot fields for form `kind`; empty until an issuer is registered.
    pub fn bot_fields(&self, kind: &str) -> Vec<(String, String)> {
        self.1.get().map(|f| f(kind)).unwrap_or_default()
    }
}

/// Vault key probes by secret name (none unless a plugin supplies one) for "Test this key".
pub fn vault_probes(
) -> std::collections::HashMap<String, std::sync::Arc<dyn lilith_vault::api::Probe>> {
    #[cfg(feature = "mail")]
    return super::mail_probe::probes();
    #[cfg(not(feature = "mail"))]
    std::collections::HashMap::new()
}
