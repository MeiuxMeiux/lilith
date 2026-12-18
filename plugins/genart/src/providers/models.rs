//! Model lists with prices, cached in `genart_model_snapshots` (append-only). [`list`]
//! fetches at most once per provider per UTC day; [`priced`] never fetches: it reads
//! the latest snapshot, then the pinned table, and refuses an unknown model.

use lilith_sdk::caps::{Ctx, HttpRequest};
use serde_json::{json, Value};

use super::call::{self, Call};
use super::price::{lookup, Pinned, Price};
use super::{GenError, CAP_MODELS};

const DAY_MS: i64 = 86_400_000;

/// UTC day number (days since 1970-01-01) of a millisecond timestamp.
pub fn utc_day(ms: i64) -> i64 {
    ms.div_euclid(DAY_MS)
}

/// Where a provider publishes its model list and how to read prices out of it.
#[derive(Debug, Clone)]
pub struct ListSource {
    pub provider: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub parse: fn(&Value) -> Vec<(String, Price)>,
}

/// Today's models for `src`: the cached snapshot, or one GET (free capability) that is
/// stored as a new snapshot. A second call the same UTC day makes zero requests.
pub async fn list<H>(
    ctx: &Ctx<'_, H>,
    src: &ListSource,
    now_ms: i64,
) -> Result<Vec<(String, Price)>, GenError> {
    let day = utc_day(now_ms);
    if let Some(m) = snapshot(ctx, &src.provider, Some(day))? {
        return Ok(m);
    }
    let mut req = HttpRequest::get(CAP_MODELS, &src.url);
    req.headers = src.headers.clone();
    req.headers
        .push(("Accept".into(), "application/json".into()));
    let resp = ctx.http(req).await?;
    let shape = |why: &str| GenError::Shape {
        provider: src.provider.clone(),
        why: why.into(),
    };
    if !(200..300).contains(&resp.status) {
        return Err(GenError::Status {
            provider: src.provider.clone(),
            status: resp.status,
        });
    }
    let v: Value = serde_json::from_slice(&resp.body).map_err(|_| shape("not json"))?;
    let models = (src.parse)(&v);
    let enc: Vec<Value> = models
        .iter()
        .map(|(id, p)| {
            json!([
                id,
                p.in_per_token,
                p.out_per_token,
                p.per_image,
                p.per_request
            ])
        })
        .collect();
    let enc = Value::Array(enc).to_string();
    ctx.execute(
        "INSERT INTO genart_model_snapshots (provider, utc_day, fetched_ms, models) VALUES (?1, ?2, ?3, ?4)",
        &[&src.provider, &day, &now_ms, &enc],
    )?;
    Ok(models)
}

/// The newest snapshot for `provider` (only from `day` when given).
pub fn snapshot<H>(
    ctx: &Ctx<'_, H>,
    provider: &str,
    day: Option<i64>,
) -> Result<Option<Vec<(String, Price)>>, GenError> {
    let rows: Vec<(String,)> = ctx.all(
        "SELECT models FROM genart_model_snapshots WHERE provider = ?1 \
         AND (?2 IS NULL OR utc_day = ?2) ORDER BY utc_day DESC, id DESC LIMIT 1",
        &[&provider, &day],
    )?;
    let Some((enc,)) = rows.into_iter().next() else {
        return Ok(None);
    };
    let v: Value = serde_json::from_str(&enc).unwrap_or_default();
    let n = |r: &Value, i: usize| r[i].as_u64().unwrap_or(0);
    let models = v.as_array().map(Vec::as_slice).unwrap_or_default().iter();
    let models = models.filter_map(|r| {
        let price = Price {
            in_per_token: n(r, 1),
            out_per_token: n(r, 2),
            per_image: n(r, 3),
            per_request: n(r, 4),
        };
        Some((r[0].as_str()?.to_string(), price))
    });
    Ok(Some(models.collect()))
}

/// Price for `model` from the latest snapshot or `pinned`; unknown is refused (and
/// logged) before any egress call.
pub fn priced<H>(ctx: &Ctx<'_, H>, call: &Call<'_>, pinned: &[Pinned]) -> Result<Price, GenError> {
    let listed = snapshot(ctx, &call.provider, None)?.unwrap_or_default();
    match lookup(&call.provider, call.model, &listed, pinned) {
        Some(p) => Ok(p),
        None => {
            call::log(ctx, call, None, "refused:unknown_price")?;
            Err(GenError::UnknownPrice {
                provider: call.provider.clone(),
                model: call.model.to_string(),
            })
        }
    }
}
