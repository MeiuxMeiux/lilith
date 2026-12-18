//! A2P dry-run plans (W5-09): per step, exactly what would be sent (method, provider
//! endpoint, JSON body), the cost line from prices.toml (integer micro-dollars) and a
//! hash an approval must name. Pure: building a plan calls nothing and stores nothing.

use lilith_ledger::prices::Prices;
use serde_json::{json, Value};

use crate::a2p_error::{A2pError, A2pResult};
use crate::a2p_form::{Brand, Campaign, HELP_KEYWORDS, OPT_OUT_KEYWORDS};
use crate::a2p_hash::hash;
use crate::a2p_rules;
use crate::setup_plan::Cost;
use crate::Config;

/// The wizard steps, in submit order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum A2pStep {
    Brand,
    Campaign,
}

impl A2pStep {
    pub const ALL: [A2pStep; 2] = [A2pStep::Brand, A2pStep::Campaign];
    /// Also the label purpose (`lilith:<instance>:brand`), shared with the setup wizard.
    pub fn as_str(self) -> &'static str {
        match self {
            A2pStep::Brand => "brand",
            A2pStep::Campaign => "campaign",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|st| st.as_str() == s)
    }
    /// Provider-neutral endpoint the submission goes to.
    pub fn endpoint(self) -> &'static str {
        match self {
            A2pStep::Brand => "/a2p/brands",
            A2pStep::Campaign => "/a2p/campaigns",
        }
    }
    fn cost(self, p: &Prices) -> A2pResult<Cost> {
        Ok(match self {
            A2pStep::Brand => Cost {
                once_micros: p.unit("sms.brand_once")?,
                month_micros: 0,
            },
            A2pStep::Campaign => Cost {
                once_micros: p.unit("sms.campaign_once")?,
                month_micros: p.unit("sms.campaign_month")?,
            },
        })
    }
}

/// One step's dry run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DryRun {
    pub step: A2pStep,
    pub method: &'static str,
    pub endpoint: &'static str,
    /// The request body as it would be sent.
    pub body: Value,
    pub cost: Cost,
    /// Hex SHA-256 over the pinned account, step, method, endpoint, body and cost.
    pub hash: String,
}

impl DryRun {
    /// The plan as the wizard shows it (never the pinned account).
    pub fn view(&self) -> Value {
        json!({ "step": self.step.as_str(), "method": self.method, "endpoint": self.endpoint,
            "body": self.body, "once_micros": self.cost.once_micros,
            "month_micros": self.cost.month_micros, "hash": self.hash })
    }
}

fn body(step: A2pStep, cfg: &Config, b: &Brand, c: Option<&Campaign>) -> A2pResult<Value> {
    let label = |p: &str| crate::label(&cfg.instance, p).map_err(A2pError::from);
    Ok(match step {
        A2pStep::Brand => json!({ "label": label("brand")?, "legal_name": b.legal_name.trim(),
            "display_name": b.display_name.trim(), "website": b.website,
            "vertical": b.vertical, "country": b.country }),
        A2pStep::Campaign => {
            let c = c.ok_or(A2pError::NoCampaign)?;
            json!({ "label": label("campaign")?, "brand_label": label("brand")?,
                "use_case": c.use_case, "description": c.description.trim(),
                "samples": c.samples.iter().map(|s| s.trim()).collect::<Vec<_>>(),
                "consent": c.consent.trim(), "opt_out_reply": c.opt_out_reply.trim(),
                "help_reply": c.help_reply.trim(), "opt_out_keywords": OPT_OUT_KEYWORDS,
                "help_keywords": HELP_KEYWORDS })
        }
    })
}

/// Rebuild the dry run for a stored body under today's settings and prices.
pub(crate) fn rebuild(step: A2pStep, cfg: &Config, p: &Prices, body: Value) -> A2pResult<DryRun> {
    let cost = step.cost(p)?;
    let hash = hash(&cfg.account, step, &body, cost);
    let (method, endpoint) = ("POST", step.endpoint());
    Ok(DryRun {
        step,
        method,
        endpoint,
        body,
        cost,
        hash,
    })
}

/// The dry run for `step`. Rule failures refuse with every failing code.
pub fn dry_run(
    step: A2pStep,
    cfg: &Config,
    brand: &Brand,
    campaign: Option<&Campaign>,
    prices: &Prices,
) -> A2pResult<DryRun> {
    let mut bad = a2p_rules::brand(brand);
    if step == A2pStep::Campaign {
        let c = campaign.ok_or(A2pError::NoCampaign)?;
        bad.extend(a2p_rules::campaign(brand, c));
    }
    if !bad.is_empty() {
        let mut uniq: Vec<&'static str> = Vec::new();
        bad.into_iter().for_each(|c| {
            if !uniq.contains(&c) {
                uniq.push(c)
            }
        });
        return Err(A2pError::Rules(uniq));
    }
    rebuild(step, cfg, prices, body(step, cfg, brand, campaign)?)
}
