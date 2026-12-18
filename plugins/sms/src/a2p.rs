//! A2P 10DLC wizard (W5-09): brand, then campaign. Each step is a dry run first.
//!
//! - [`A2p::plan`] validates the form ([`crate::a2p_rules`]), builds the [`DryRun`]
//!   (what, where, cost) and records a `created` event plus a kernel audit row.
//! - [`A2p::approve`] (the routes ask for step-up) records `approved` plus an audit row.
//! - [`A2p::execute`] submits an approved, still-current plan to the host's provider.
//!   A live provider first holds the cost on the ledger under [`A2P_SCOPE`]: with no
//!   cap row the cap is $0 and every live call is refused before the provider is called;
//!   then it needs a [`KeeperApproval`], which cannot be made in this crate.

use std::sync::Arc;

use lilith_ledger::prices::Prices;
use lilith_store::{AuditEvent, PluginStore};

use crate::a2p_error::{A2pError, A2pResult};
use crate::a2p_fake::A2pProvider;
use crate::a2p_form::{Brand, Campaign};
use crate::a2p_plan::{dry_run, rebuild, A2pStep, DryRun};

#[path = "a2p_exec.rs"]
mod exec;
#[path = "a2p_recon.rs"]
pub(crate) mod recon;
use crate::a2p_store::{self, Event, Stored};
use crate::{Budget, Clock, Config};
pub use recon::{Stuck, STUCK_AFTER_MS};

/// Ledger scope of live A2P submissions (the live cap; default $0).
pub const A2P_SCOPE: &str = "sms:a2p";

/// The wizard over one store, optional provider, ledger and settings snapshot.
pub struct A2p {
    pub(crate) store: PluginStore,
    pub(crate) provider: Option<Arc<dyn A2pProvider>>,
    pub(crate) budget: Arc<dyn Budget>,
    pub(crate) cfg: Config,
    pub(crate) prices: Prices,
    pub(crate) clock: Clock,
}

impl std::fmt::Debug for A2p {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("A2p").finish_non_exhaustive()
    }
}

impl A2p {
    pub fn new(
        store: PluginStore,
        provider: Option<Arc<dyn A2pProvider>>,
        budget: Arc<dyn Budget>,
        cfg: Config,
        prices: Prices,
        clock: Clock,
    ) -> Self {
        Self {
            store,
            provider,
            budget,
            cfg,
            prices,
            clock,
        }
    }

    pub fn plans(&self) -> A2pResult<Vec<Stored>> {
        self.store.read(|t| Ok(a2p_store::all(t)))?
    }

    pub(crate) fn event(&self, run: &DryRun, ev: Event, res: &str, by: &str) -> A2pResult<()> {
        let now = (self.clock)();
        let audit = AuditEvent {
            actor: by.into(),
            action: format!("sms.a2p_{}", ev.as_str()),
            target: format!("sms:a2p:{}", run.step.as_str()),
            data: format!(
                "plan {} cost {}+{}/mo",
                &run.hash[..12],
                run.cost.once_micros,
                run.cost.month_micros
            ),
        };
        self.store.write_audited(|t| {
            let r = a2p_store::record(t, run, ev, res, now, by);
            r.map_err(|e| lilith_store::Error::Refused(e.to_string()))?;
            Ok(((), Some(audit)))
        })?;
        Ok(())
    }

    /// Validate and plan one step; records `created` (audited). Same plan twice = one row.
    pub fn plan(
        &self,
        step: A2pStep,
        b: &Brand,
        c: Option<&Campaign>,
        by: &str,
    ) -> A2pResult<DryRun> {
        let run = dry_run(step, &self.cfg, b, c, &self.prices)?;
        if self
            .store
            .read(|t| Ok(a2p_store::get(t, &run.hash)))??
            .is_none()
        {
            self.event(&run, Event::Created, "", by)?;
        }
        Ok(run)
    }

    /// The stored plan for `hash`, rebuilt under today's settings: changed = stale.
    pub(crate) fn current(&self, hash: &str) -> A2pResult<(Stored, DryRun)> {
        let s = self
            .store
            .read(|t| Ok(a2p_store::get(t, hash)))??
            .ok_or(A2pError::NoPlan)?;
        let run = rebuild(s.step, &self.cfg, &self.prices, s.body.clone())?;
        if run.hash != s.hash {
            return Err(A2pError::Stale);
        }
        Ok((s, run))
    }

    /// The owner's yes to one plan (audited). Already approved or executed = no new row.
    pub fn approve(&self, hash: &str, by: &str) -> A2pResult<DryRun> {
        let (s, run) = self.current(hash)?;
        if s.state == Event::Created {
            self.event(&run, Event::Approved, "", by)?;
        }
        Ok(run)
    }
}
