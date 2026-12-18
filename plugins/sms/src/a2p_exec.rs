//! [`A2p::execute`]: submit an approved, still-current plan. A live provider first holds
//! the cost under [`A2P_SCOPE`] (no cap row = $0 = refused before any call), then needs
//! a [`KeeperApproval`]; the hold is released on refusal or failure. Right before the
//! provider call the step is claimed (`sms_a2p_claims`, 0005): one submit per step, ever.

use super::{A2p, A2P_SCOPE};
use crate::a2p_error::{A2pError, A2pResult};
use crate::a2p_plan::{A2pStep, DryRun};
use crate::a2p_store::Event;
use crate::error::sql_int;
use crate::KeeperApproval;

impl A2p {
    /// Submit an approved plan. Executed already = its resource id, no provider call.
    pub fn execute(
        &self,
        hash: &str,
        keeper: Option<&KeeperApproval>,
        by: &str,
    ) -> A2pResult<String> {
        let (s, run) = self.current(hash)?;
        match s.state {
            Event::Executed => return Ok(s.resource_id),
            Event::Created => return Err(A2pError::NotApproved),
            Event::Approved => {}
        }
        let done = |st: A2pStep| {
            self.plans()
                .map(|v| v.iter().any(|p| p.step == st && p.state == Event::Executed))
        };
        let step = run.step.as_str();
        if done(run.step)? {
            return Err(A2pError::Order {
                step,
                why: "already submitted",
            });
        }
        if run.step == A2pStep::Campaign && !done(A2pStep::Brand)? {
            return Err(A2pError::Order {
                step,
                why: "brand first",
            });
        }
        let p = self.provider.as_ref().ok_or(A2pError::NotWired)?;
        if self.cfg.account.is_empty() || p.account() != self.cfg.account {
            return Err(A2pError::AccountMismatch);
        }
        let hold = if p.is_live() {
            let h = self
                .budget
                .reserve(A2P_SCOPE, run.cost.due_now())
                .map_err(A2pError::Budget)?;
            if keeper.is_none() {
                self.budget.release(&h);
                return Err(A2pError::KeeperOnly);
            }
            Some(h)
        } else {
            None
        };
        if let Err(e) = self.claim(&run, by) {
            if let Some(h) = &hold {
                self.budget.release(h);
            }
            return Err(e);
        }
        let out = p.submit(&run);
        match (&out, &hold) {
            (Ok(_), Some(h)) => self.budget.commit(h, run.cost.due_now()),
            (Err(_), Some(h)) => self.budget.release(h),
            _ => {}
        }
        let id = out.map_err(A2pError::Provider)?;
        self.event(&run, Event::Executed, &id, by)?;
        Ok(id)
    }

    /// Insert the step's claim row in one write transaction; a row already there (a
    /// concurrent run, or an earlier one never recorded as executed) = [`A2pError::InFlight`].
    /// After an operator release the next claim generation is free ([`super::recon`]).
    fn claim(&self, run: &DryRun, by: &str) -> A2pResult<()> {
        let at = sql_int((self.clock)())?;
        let (step, hash) = (run.step.as_str(), run.hash.as_str());
        let won = self
            .store
            .write(|t| super::recon::claim(t, step, hash, at, by))?;
        if won {
            Ok(())
        } else {
            Err(A2pError::InFlight(step))
        }
    }
}
