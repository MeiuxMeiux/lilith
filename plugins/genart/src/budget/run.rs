//! The budgeted flow: stored result? -> estimate -> reserve -> provider call ->
//! commit (success, result stored) or release (any failure).

use std::future::Future;

use lilith_sdk::caps::Ctx;
use serde_json::Value;

use super::key::{self, Row};
use super::quote::{call_for, image_cost, text_cost, Plan};
use super::{BudgetError, Served};
use crate::providers::call;
use crate::providers::{GenError, ImageOut, ImageProvider, ImageRequest};
use crate::providers::{TextOut, TextProvider, TextRequest};

/// Encode an output for `genart_results`, and decode a stored one.
type Codec<T> = (fn(&T) -> Value, fn(&Value) -> Result<T, BudgetError>);

/// One budgeted call. `send` runs only after the hold is granted.
async fn run<H, T, F: Future<Output = Result<T, GenError>>>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    row: Row<'_>,
    prompt: &str,
    send: impl FnOnce() -> F,
    codec: Codec<T>,
) -> Result<Served<T>, BudgetError> {
    if let Some(v) = key::load(ctx, row.key)? {
        let c = call_for(row.provider, row.kind, row.model, prompt, row.at_ms);
        call::log(ctx, &c, None, "dedupe")?;
        return Ok(Served {
            out: (codec.1)(&v)?,
            cost_micro_usd: 0,
            cached: true,
        });
    }
    let hold = plan.spend.reserve(plan.scope, row.provider, row.cost)?;
    match send().await {
        Ok(out) => {
            plan.spend.commit(&hold, row.cost)?;
            key::store(ctx, &row, &(codec.0)(&out))?;
            Ok(Served {
                out,
                cost_micro_usd: row.cost,
                cached: false,
            })
        }
        Err(e) => {
            plan.spend.release(&hold)?;
            Err(e.into())
        }
    }
}

/// Text through `p` under `plan`: stored result at $0, else reserve, run, settle.
pub async fn text<H, P: TextProvider<H>>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    p: &P,
    q: &TextRequest,
) -> Result<Served<TextOut>, BudgetError> {
    let id = p.id();
    let key = key::text_key(&id, q);
    let cost = if key::load(ctx, &key)?.is_some() {
        0
    } else {
        text_cost(ctx, plan, &id, q)?
    };
    let row = Row {
        key: &key,
        kind: "text",
        provider: &id,
        model: &q.model,
        cost,
        at_ms: q.at_ms,
    };
    run(
        ctx,
        plan,
        row,
        &q.prompt,
        || p.text(ctx, q),
        (key::text_json, key::text_from),
    )
    .await
}

/// Images through `p` under `plan`.
pub async fn image<H, P: ImageProvider<H>>(
    ctx: &Ctx<'_, H>,
    plan: &Plan<'_>,
    p: &P,
    q: &ImageRequest,
) -> Result<Served<ImageOut>, BudgetError> {
    let id = p.id();
    let key = key::image_key(&id, q);
    let cost = if key::load(ctx, &key)?.is_some() {
        0
    } else {
        image_cost(ctx, plan, &id, q)?
    };
    let row = Row {
        key: &key,
        kind: "image",
        provider: &id,
        model: &q.model,
        cost,
        at_ms: q.at_ms,
    };
    run(
        ctx,
        plan,
        row,
        &q.prompt,
        || p.image(ctx, q),
        (key::image_json, key::image_from),
    )
    .await
}
