//! Setup wizard (W5-12a): a resumable, approval-gated run of the six [`Step`]s.
//!
//! - [`Setup::plan`] is a dry run: actions, label, cost line, hash; no provider call.
//! - [`Setup::apply`] needs an [`Approval`] naming that step's current plan hash, runs
//!   steps in order, adopts a resource already carrying our label (never duplicates)
//!   and appends one insert-only row. Resume = the first step without a row.
//! - Paid steps reserve on the ledger first (scope [`SETUP_SCOPE`]); a $0 cap refuses.
//! - A live provider is refused with [`SetupError::KeeperOnly`] unless a
//!   [`KeeperApproval`] is given, and none can be made in this crate.

use std::sync::Arc;

use lilith_ledger::prices::Prices;
use lilith_store::PluginStore;

use crate::setup_apply::provider;
use crate::setup_error::{SetupError, SetupResult};
use crate::setup_fake::{Labelled, Resource, SetupProvider};
use crate::setup_plan::{plan, Plan, Step, StepPlan};
use crate::setup_store::{self, Applied};
use crate::{Budget, Clock, Config};

/// Budget scope of paid registration steps.
pub const SETUP_SCOPE: &str = "sms:setup";

/// The owner's yes to exactly one step plan (by hash). A changed plan voids it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub step: Step,
    pub hash: String,
}

impl Approval {
    pub fn of(p: &StepPlan) -> Self {
        Self {
            step: p.step,
            hash: p.hash.clone(),
        }
    }
}

/// The keeper's go-ahead for live (paid) registration. No constructor exists here:
/// ```compile_fail
/// let _k = lilith_plugin_sms::KeeperApproval { _keeper: () };
/// ```
#[derive(Debug)]
pub struct KeeperApproval {
    _keeper: (),
}

/// The wizard over one store, provider, ledger and settings snapshot.
pub struct Setup {
    pub(crate) store: PluginStore,
    pub(crate) provider: Arc<dyn SetupProvider>,
    pub(crate) budget: Arc<dyn Budget>,
    pub(crate) cfg: Config,
    pub(crate) prices: Prices,
    pub(crate) clock: Clock,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup").finish_non_exhaustive()
    }
}

impl Setup {
    pub fn new(
        store: PluginStore,
        provider: Arc<dyn SetupProvider>,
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

    /// The dry run (pure: no provider call).
    pub fn plan(&self) -> SetupResult<Plan> {
        plan(&self.cfg, &self.prices)
    }
    pub fn applied(&self) -> SetupResult<Vec<Applied>> {
        self.store.read(|t| Ok(setup_store::applied(t)))?
    }
    /// The first unapplied step (`None` = done).
    pub fn next(&self) -> SetupResult<Option<Step>> {
        self.store.read(|t| Ok(setup_store::next(t)))?
    }

    /// Existing resources of `step`'s kind that carry our label; others are not shown.
    pub fn adoptable(&self, step: Step) -> SetupResult<Vec<Labelled<Resource>>> {
        let label = crate::label(&self.cfg.instance, step.as_str())?;
        let all = self.provider.list(step).map_err(provider)?;
        Ok(all
            .into_iter()
            .filter_map(|r| Labelled::matching(r, &label))
            .collect())
    }

    /// Apply one approved step. Already applied: returns its row, no provider call.
    pub fn apply(
        &self,
        step: Step,
        approval: Option<&Approval>,
        keeper: Option<&KeeperApproval>,
        by: &str,
    ) -> SetupResult<Applied> {
        if self.provider.is_live() && keeper.is_none() {
            return Err(SetupError::KeeperOnly);
        }
        let plan = self.plan()?;
        let sp = plan
            .get(step)
            .ok_or(SetupError::Invalid("no such step".into()))?;
        let a = approval.ok_or(SetupError::NoApproval(step.as_str()))?;
        if a.step != step || a.hash != sp.hash {
            return Err(SetupError::StaleApproval(step.as_str()));
        }
        if let Some(done) = self.applied()?.into_iter().find(|d| d.step == step) {
            return Ok(done);
        }
        match self.next()? {
            Some(n) if n == step => {}
            n => {
                let next = n.map_or("done", Step::as_str);
                return Err(SetupError::OutOfOrder {
                    step: step.as_str(),
                    next,
                });
            }
        }
        let acct = self.provider.account();
        if self.cfg.account.is_empty() || acct != self.cfg.account {
            return Err(SetupError::AccountMismatch);
        }
        let (res, adopted) = crate::setup_apply::ensure(self, sp)?;
        let now = (self.clock)();
        self.store
            .write(|t| Ok(setup_store::record(t, sp, &res, adopted, now, by)))?
    }
}
