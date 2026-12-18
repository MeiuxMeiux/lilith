//! Quotes: the estimate the generate button shows before running ($0 when a stored
//! result exists) and the cap hint if the ledger would refuse. Holds nothing.

use lilith_sdk::caps::Ctx;

use super::key;
use super::{BudgetError, Quote, Spend, SpendError};
use crate::providers::call::Call;
use crate::providers::models::priced;
use crate::providers::price::{image_estimate, text_estimate, Estimate, Pinned};
use crate::providers::{GenError, ImageRequest, TextRequest};

/// Where a request is charged: ledger, scope (see [`super::art_scope`]) and the
/// pinned prices of the provider being used.
#[derive(Debug, Clone, Copy)]
pub struct Plan<'a> {
    pub spend: &'a dyn Spend,
    pub scope: &'a str,
    pub pinned: &'a [Pinned],
}

pub(super) fn call_for<'r>(
    provider: &str,
    kind: &'static str,
    model: &'r str,
    prompt: &'r str,
    at: i64,
) -> Call<'r> {
    Call {
        provider: provider.into(),
        kind,
        model,
        prompt,
        at_ms: at,
        estimate: Estimate { micro_usd: 0 },
    }
}

pub(super) fn text_cost<H>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    id: &str,
    q: &TextRequest,
) -> Result<u64, GenError> {
    let c = call_for(id, "text", &q.model, &q.prompt, q.at_ms);
    let p = priced(ctx, &c, plan.pinned)?;
    Ok(text_estimate(&p, &q.prompt, q.max_tokens).micro_usd)
}

pub(super) fn image_cost<H>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    id: &str,
    q: &ImageRequest,
) -> Result<u64, GenError> {
    let c = call_for(id, "image", &q.model, &q.prompt, q.at_ms);
    let p = priced(ctx, &c, plan.pinned)?;
    Ok(image_estimate(&p, q.n).micro_usd)
}

fn quote<H>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    key: &str,
    cost: impl FnOnce() -> Result<u64, GenError>,
) -> Result<Quote, BudgetError> {
    if key::load(ctx, key)?.is_some() {
        return Ok(Quote {
            micro_usd: 0,
            cached: true,
            refusal: None,
        });
    }
    let micro_usd = cost()?;
    let refusal = match plan.spend.check(plan.scope, micro_usd) {
        Ok(()) => None,
        Err(SpendError::Cap(c)) => Some(super::hint(&c)),
        Err(e) => return Err(e.into()),
    };
    Ok(Quote {
        micro_usd,
        cached: false,
        refusal,
    })
}

/// Estimate for a text request to provider `id` ($0 when a stored result exists).
pub fn quote_text<H>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    id: &str,
    q: &TextRequest,
) -> Result<Quote, BudgetError> {
    quote(ctx, plan, &key::text_key(id, q), || {
        text_cost(ctx, plan, id, q)
    })
}

/// Estimate for an image request to provider `id`.
pub fn quote_image<H>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    id: &str,
    q: &ImageRequest,
) -> Result<Quote, BudgetError> {
    quote(ctx, plan, &key::image_key(id, q), || {
        image_cost(ctx, plan, id, q)
    })
}
