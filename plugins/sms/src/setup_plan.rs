//! The dry-run plan: six ordered steps, each with its actions, the labelled resource it
//! ensures, a cost line from prices.toml (integer micro-dollars) and a hash that an
//! [`Approval`] must name. Pure: building a plan calls no provider.

use lilith_ledger::prices::Prices;
use sha2::{Digest, Sha256};

use crate::setup_error::SetupResult;
use crate::Config;

/// The wizard steps, in apply order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Step {
    Subaccount,
    Brand,
    Campaign,
    Service,
    Number,
    Webhooks,
}

impl Step {
    pub const ALL: [Step; 6] = [
        Step::Subaccount,
        Step::Brand,
        Step::Campaign,
        Step::Service,
        Step::Number,
        Step::Webhooks,
    ];
    /// Also the label purpose: `lilith:<instance>:<step>`.
    pub fn as_str(self) -> &'static str {
        match self {
            Step::Subaccount => "subaccount",
            Step::Brand => "brand",
            Step::Campaign => "campaign",
            Step::Service => "service",
            Step::Number => "number",
            Step::Webhooks => "webhooks",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|st| st.as_str() == s)
    }
    /// prices.toml keys: (one-time, monthly). `None` = free.
    fn price_keys(self) -> (Option<&'static str>, Option<&'static str>) {
        match self {
            Step::Brand => (Some("sms.brand_once"), None),
            Step::Campaign => (Some("sms.campaign_once"), Some("sms.campaign_month")),
            Step::Number => (None, Some("sms.number_month")),
            _ => (None, None),
        }
    }
}

/// A cost line in micro-dollars. A step is paid when either part is non-zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    pub once_micros: u64,
    pub month_micros: u64,
}

impl Cost {
    pub fn is_paid(self) -> bool {
        self.once_micros > 0 || self.month_micros > 0
    }
    /// Reserved on apply: the one-time fee plus the first month.
    pub fn due_now(self) -> u64 {
        self.once_micros.saturating_add(self.month_micros)
    }
}

/// One step of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepPlan {
    pub step: Step,
    pub actions: Vec<String>,
    /// The one resource this step ensures (created, or adopted when already labelled).
    pub label: String,
    pub cost: Cost,
    /// Hex SHA-256 over everything above plus the pinned account.
    pub hash: String,
}

/// The whole dry run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub steps: Vec<StepPlan>,
}

impl Plan {
    /// Every cost line summed (checked; overflow saturates, which no cap admits).
    pub fn total(&self) -> Cost {
        self.steps.iter().fold(Cost::default(), |a, s| Cost {
            once_micros: a.once_micros.saturating_add(s.cost.once_micros),
            month_micros: a.month_micros.saturating_add(s.cost.month_micros),
        })
    }
    pub fn get(&self, step: Step) -> Option<&StepPlan> {
        self.steps.iter().find(|s| s.step == step)
    }
}

fn actions(step: Step, label: &str) -> Vec<String> {
    let what = match step {
        Step::Subaccount => "subaccount under the pinned account",
        Step::Brand => "brand registration",
        Step::Campaign => "messaging campaign for the brand",
        Step::Service => "messaging service bound to the campaign",
        Step::Number => "phone number, attached to the service",
        Step::Webhooks => "inbound + status webhooks to /p/sms/hook/*",
    };
    vec![
        format!("adopt the {what} labelled {label} if it exists"),
        format!("otherwise create the {what}, labelled {label}"),
    ]
}

/// The plan for `cfg` priced from `prices`. A missing price key is an error, never 0.
pub fn plan(cfg: &Config, prices: &Prices) -> SetupResult<Plan> {
    let mut steps = Vec::with_capacity(Step::ALL.len());
    for step in Step::ALL {
        let label = crate::label(&cfg.instance, step.as_str())?;
        let (o, m) = step.price_keys();
        let price = |k: Option<&str>| k.map_or(Ok(0), |k| prices.unit(k));
        let cost = Cost {
            once_micros: price(o)?,
            month_micros: price(m)?,
        };
        let actions = actions(step, &label);
        let mut h = Sha256::new();
        let head = [cfg.account.as_str(), step.as_str(), label.as_str()];
        for part in head.into_iter().chain(actions.iter().map(String::as_str)) {
            h.update(part.as_bytes());
            h.update([0]);
        }
        h.update(cost.once_micros.to_be_bytes());
        h.update(cost.month_micros.to_be_bytes());
        let hash = hex::encode(h.finalize());
        steps.push(StepPlan {
            step,
            actions,
            label,
            cost,
            hash,
        });
    }
    Ok(Plan { steps })
}
