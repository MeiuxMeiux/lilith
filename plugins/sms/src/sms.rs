//! The service: store, provider, budget, settings snapshot, clock.

use std::sync::Arc;

use lilith_store::PluginStore;

use crate::error::{sql_int, Result};
use crate::live::{Live, Mode};
use crate::provider::{Pinned, SmsProvider};
use crate::seal::Sealer;
use crate::{state, Budget, Config, State};

/// Milliseconds since the Unix epoch.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

pub fn system_clock() -> Clock {
    Arc::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    })
}

/// SMS on a lilith-store database migrated with the plugin's migrations. The host
/// builds one per request from the live settings (like credits).
pub struct Sms {
    pub(crate) store: PluginStore,
    /// Private on purpose: reachable only through [`Sms::mode`] -> [`Live`].
    provider: Arc<dyn SmsProvider>,
    pub(crate) budget: Arc<dyn Budget>,
    /// Seals numbers at rest and keys their index (vault-backed in the host).
    pub(crate) sealer: Arc<dyn Sealer>,
    pub(crate) cfg: Config,
    pub(crate) clock: Clock,
}

impl std::fmt::Debug for Sms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sms")
            .field("cfg", &self.cfg)
            .finish_non_exhaustive()
    }
}

impl Sms {
    pub fn new(
        store: PluginStore,
        provider: Arc<dyn SmsProvider>,
        budget: Arc<dyn Budget>,
        sealer: Arc<dyn Sealer>,
        cfg: Config,
        clock: Clock,
    ) -> Self {
        Self {
            store,
            provider,
            budget,
            sealer,
            cfg,
            clock,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub(crate) fn now(&self) -> u64 {
        (self.clock)()
    }

    /// The stored state; an empty pinned account reads as `not_set_up`.
    pub fn state(&self) -> Result<State> {
        if self.cfg.account.is_empty() {
            return Ok(State::NotSetUp);
        }
        Ok(self.store.read(state::current)?)
    }

    /// Append a state revision (admin or health check).
    pub fn set_state(&self, s: State, reason: &str, by: &str) -> Result<()> {
        let now = sql_int(self.now())?;
        Ok(self.store.write(|t| state::set(t, s, reason, by, now))?)
    }

    /// Newest opt-out revision per number, masked (admin list); `limit` from `offset`.
    pub fn optouts(&self, limit: i64, offset: i64) -> Result<Vec<crate::optout::Listed>> {
        let now = sql_int(self.now())?;
        let s = self.sealer.as_ref();
        crate::seal::write(&self.store, |t| {
            crate::optout::list(t, s, (limit, offset), now)
        })
    }

    /// Is `number` opted out right now (lookup by keyed index)?
    pub fn is_opted_out(&self, number: &str) -> Result<bool> {
        let now = sql_int(self.now())?;
        let s = self.sealer.as_ref();
        crate::seal::write(&self.store, |t| crate::optout::opted_out(t, s, number, now))
    }

    /// Read the state live. Only live states yield a provider handle.
    pub fn mode(&self) -> Result<Mode<'_>> {
        let s = self.state()?;
        if !s.is_live() {
            return Ok(Mode::Inert(s));
        }
        let pinned = Pinned {
            p: self.provider.as_ref(),
            account: &self.cfg.account,
            instance: &self.cfg.instance,
        };
        Ok(Mode::Live(Live::new(pinned, s)))
    }
}
