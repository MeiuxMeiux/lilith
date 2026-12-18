//! OpenAI-shaped wire format shared by every adapter: chat completions and image
//! generations, plus the priced flow (price -> estimate -> send -> parse).

use lilith_sdk::caps::{Ctx, HttpRequest};
use serde_json::{json, Value};

use super::call::{self, Call};
use super::models::priced;
use super::price::{image_estimate, text_estimate, Estimate, Pinned};
use super::{GenError, Image, ImageOut, ImageRequest, TextOut, TextRequest, BEARER_REF};

/// Where and how one adapter sends (capability, endpoint, vault secret name).
#[derive(Debug, Clone, Copy)]
pub(super) struct Route<'a> {
    pub provider: &'a str,
    pub capability: &'a str,
    pub url: &'a str,
    pub secret: &'a str,
    pub pinned: &'a [Pinned],
}

fn post(r: &Route<'_>, body: &Value) -> HttpRequest {
    HttpRequest {
        capability: r.capability.into(),
        method: "POST".into(),
        url: r.url.into(),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            ("Content-Type".into(), "application/json".into()),
            // The vault holds the raw key; the host sends `Bearer <key>`.
            ("Authorization".into(), format!("{BEARER_REF}{}", r.secret)),
        ],
        body: Some(body.to_string().into_bytes()),
    }
}

fn shape(provider: &str, why: &str) -> GenError {
    GenError::Shape {
        provider: provider.into(),
        why: why.into(),
    }
}

fn call<'r>(
    r: &Route<'_>,
    kind: &'static str,
    model: &'r str,
    prompt: &'r str,
    at: i64,
) -> Call<'r> {
    Call {
        provider: r.provider.into(),
        kind,
        model,
        prompt,
        at_ms: at,
        estimate: Estimate { micro_usd: 0 },
    }
}

/// Chat completion: one user message, `max_tokens` bounds the estimate.
pub(super) async fn text<H>(
    ctx: &Ctx<'_, H>,
    r: Route<'_>,
    q: &TextRequest,
) -> Result<TextOut, GenError> {
    let mut c = call(&r, "text", &q.model, &q.prompt, q.at_ms);
    let price = priced(ctx, &c, r.pinned)?;
    c.estimate = text_estimate(&price, &q.prompt, q.max_tokens);
    let body = json!({
        "model": q.model,
        "messages": [{"role": "user", "content": q.prompt}],
        "max_tokens": q.max_tokens,
    });
    let resp = call::send(ctx, &c, post(&r, &body)).await?;
    let v: Value = serde_json::from_slice(&resp.body).map_err(|_| shape(r.provider, "not json"))?;
    let text = v["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| shape(r.provider, "no choices[0].message.content"))?;
    Ok(TextOut {
        text: text.to_string(),
        estimate: c.estimate,
    })
}

/// Image generation: `n` images of `size`, base64 or URL per item.
pub(super) async fn image<H>(
    ctx: &Ctx<'_, H>,
    r: Route<'_>,
    q: &ImageRequest,
) -> Result<ImageOut, GenError> {
    let mut c = call(&r, "image", &q.model, &q.prompt, q.at_ms);
    let price = priced(ctx, &c, r.pinned)?;
    c.estimate = image_estimate(&price, q.n);
    let body = json!({"model": q.model, "prompt": q.prompt, "size": q.size, "n": q.n});
    let resp = call::send(ctx, &c, post(&r, &body)).await?;
    let v: Value = serde_json::from_slice(&resp.body).map_err(|_| shape(r.provider, "not json"))?;
    let data = v["data"]
        .as_array()
        .ok_or_else(|| shape(r.provider, "no data[]"))?;
    let images = data
        .iter()
        .map(|d| match (d["b64_json"].as_str(), d["url"].as_str()) {
            (Some(b), _) => Ok(Image::B64(b.into())),
            (None, Some(u)) => Ok(Image::Url(u.into())),
            _ => Err(shape(r.provider, "item without b64_json or url")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ImageOut {
        images,
        estimate: c.estimate,
    })
}
