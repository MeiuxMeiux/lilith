//! Request keys and stored results. The key is sha256 over a canonical JSON of what the
//! provider is asked (never the caller's clock); `genart_results` holds one output per
//! key, append-only, so a repeat is served at $0.

use lilith_sdk::caps::Ctx;
use serde_json::{json, Value};

use super::BudgetError;
use crate::providers::call::sha256_hex;
use crate::providers::price::Estimate;
use crate::providers::{Image, ImageOut, ImageRequest, TextOut, TextRequest};

/// Key of a text request to `provider`.
pub fn text_key(provider: &str, q: &TextRequest) -> String {
    let v = json!(["text", provider, q.model, q.prompt, q.max_tokens]);
    sha256_hex(v.to_string().as_bytes())
}

/// Key of an image request to `provider`.
pub fn image_key(provider: &str, q: &ImageRequest) -> String {
    let v = json!(["image", provider, q.model, q.prompt, q.size, q.n]);
    sha256_hex(v.to_string().as_bytes())
}

fn zero() -> Estimate {
    Estimate { micro_usd: 0 }
}

fn bad(why: &str) -> BudgetError {
    BudgetError::Stored(why.into())
}

/// The stored output for `key`, if any.
pub(super) fn load<H>(ctx: &Ctx<'_, H>, key: &str) -> Result<Option<Value>, BudgetError> {
    let rows: Vec<(String,)> = ctx
        .all(
            "SELECT output FROM genart_results WHERE request_sha256 = ?1",
            &[&key],
        )
        .map_err(crate::providers::GenError::from)?;
    let Some((out,)) = rows.into_iter().next() else {
        return Ok(None);
    };
    serde_json::from_str(&out)
        .map(Some)
        .map_err(|_| bad("not json"))
}

/// One row: what was asked (by key), what came back, what it cost.
pub(super) struct Row<'a> {
    pub key: &'a str,
    pub kind: &'static str,
    pub provider: &'a str,
    pub model: &'a str,
    pub cost: u64,
    pub at_ms: i64,
}

pub(super) fn store<H>(ctx: &Ctx<'_, H>, r: &Row<'_>, out: &Value) -> Result<(), BudgetError> {
    let cost = i64::try_from(r.cost).unwrap_or(i64::MAX);
    ctx.execute(
        "INSERT OR IGNORE INTO genart_results (request_sha256, kind, provider, model, \
         output, cost_micro_usd, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            &r.key,
            &r.kind,
            &r.provider,
            &r.model,
            &out.to_string(),
            &cost,
            &r.at_ms,
        ],
    )
    .map_err(crate::providers::GenError::from)?;
    Ok(())
}

pub(super) fn text_json(t: &TextOut) -> Value {
    json!({ "text": t.text })
}

pub(super) fn text_from(v: &Value) -> Result<TextOut, BudgetError> {
    let text = v["text"].as_str().ok_or_else(|| bad("no text"))?;
    Ok(TextOut {
        text: text.into(),
        estimate: zero(),
    })
}

pub(super) fn image_json(o: &ImageOut) -> Value {
    let items: Vec<Value> = o
        .images
        .iter()
        .map(|i| match i {
            Image::B64(b) => json!({ "b64": b }),
            Image::Url(u) => json!({ "url": u }),
        })
        .collect();
    json!({ "images": items })
}

pub(super) fn image_from(v: &Value) -> Result<ImageOut, BudgetError> {
    let items = v["images"].as_array().ok_or_else(|| bad("no images"))?;
    let images = items
        .iter()
        .map(|i| match (i["b64"].as_str(), i["url"].as_str()) {
            (Some(b), _) => Ok(Image::B64(b.into())),
            (None, Some(u)) => Ok(Image::Url(u.into())),
            _ => Err(bad("image without b64 or url")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ImageOut {
        images,
        estimate: zero(),
    })
}
