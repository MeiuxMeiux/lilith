//! Funnels wiring (F8-07, feature `funnels`, off by default): the plugin over a store
//! handle walled to `funnels_` and audited to the kernel chain, with its host ports:
//! live sessions and RBAC, the vault seal (`seal:funnels`) for lead addresses, an own
//! Anansi guard on the capture POST ([`super::funnels_bot`]) and the mail list's double
//! opt-in (mail off or no mail key: the confirm mail stays queued). Ports: [`super::funnels_host`].

use std::net::IpAddr;
use std::sync::Arc;

use lilith_anansi::Anansi;
use lilith_auth::session::Sessions;
use lilith_kernel::config::Loaded;
use lilith_plugin_funnels::web::Web;
use lilith_plugin_funnels::{Book, BotCheck, Mounted};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store};

use super::funnels_host::{Lists, Live, Vault};
use super::Wiring;

/// The capture POST's bot check: hidden fields out, a verdict in.
struct Guard(Option<Anansi>);

impl BotCheck for Guard {
    fn fields(&self) -> Vec<(String, String)> {
        self.0
            .as_ref()
            .map(super::funnels_bot::form)
            .unwrap_or_default()
    }
    fn human(&self, ip: Option<IpAddr>, form: &[(String, String)]) -> bool {
        // No guard (the policy failed to build): fail closed.
        self.0
            .as_ref()
            .is_some_and(|g| super::funnels_bot::human(g, ip, form))
    }
}

/// The funnels plugin with its web half wired.
pub fn plugin(
    store: &Store,
    sessions: &Sessions,
    wiring: &Wiring,
    loaded: &Loaded,
    listen: &str,
) -> Arc<dyn Plugin> {
    // The prefix is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), "funnels_").expect("funnels prefix");
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let book = Book::new(
        handle.with_audit(sink),
        Arc::new(Vault(wiring.clone())),
        Arc::new(super::now_ms),
    );
    let guard = super::funnels_bot::build(store)
        .map_err(|e| tracing::error!("funnels: bot guard off, captures refused: {e}"))
        .ok();
    #[cfg(feature = "mail")]
    let (from, _, base) = super::mail_admin::cfg(loaded, listen);
    #[cfg(not(feature = "mail"))] // REL-08: no mail plugin, no list opt-in to address
    let (from, base, _) = (String::new(), String::new(), (loaded, listen));
    let lists = Lists {
        wiring: wiring.clone(),
        from,
        base,
    };
    let live = Live {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    Arc::new(Mounted(Web {
        book,
        bot: Arc::new(Guard(guard)),
        mail: Arc::new(lists),
        session: Arc::new(live),
    }))
}
