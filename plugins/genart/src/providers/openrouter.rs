//! OpenRouter: text via chat completions; model list with per-token prices.

use lilith_sdk::caps::Ctx;
use serde_json::Value;

use super::models::ListSource;
use super::price::{usd_nano, Pinned, Price, PINNED};
use super::wire::{self, Route};
use super::{Fut, TextOut, TextProvider, TextRequest, BEARER_REF, CAP_TEXT};

pub const HOST: &str = "openrouter.ai";
pub const ID: &str = "openrouter";
/// Vault name; its value is the raw API key (sent as `Bearer <key>`).
pub const SECRET: &str = "openrouter_api_key";

/// The OpenRouter text adapter.
#[derive(Debug, Clone, Copy)]
pub struct OpenRouter {
    pub pinned: &'static [Pinned],
}

impl Default for OpenRouter {
    fn default() -> Self {
        Self { pinned: PINNED }
    }
}

impl OpenRouter {
    /// `GET /api/v1/models` (prices are USD per token, as decimal strings).
    pub fn list_source(&self) -> ListSource {
        ListSource {
            provider: ID.into(),
            url: format!("https://{HOST}/api/v1/models"),
            headers: vec![("Authorization".into(), format!("{BEARER_REF}{SECRET}"))],
            parse,
        }
    }
}

/// `{"data": [{"id", "pricing": {"prompt", "completion", "image", "request"}}]}`.
/// Models whose prompt or completion price is unknown are left out (so refused).
pub fn parse(v: &Value) -> Vec<(String, Price)> {
    let rows = v["data"].as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter()
        .filter_map(|m| {
            let p = &m["pricing"];
            let opt = |k: &str| {
                if p[k].is_null() {
                    Some(0)
                } else {
                    usd_nano(&p[k])
                }
            };
            let price = Price {
                in_per_token: usd_nano(&p["prompt"])?,
                out_per_token: usd_nano(&p["completion"])?,
                per_image: opt("image")?,
                per_request: opt("request")?,
            };
            Some((m["id"].as_str()?.to_string(), price))
        })
        .collect()
}

impl<H> TextProvider<H> for OpenRouter {
    fn id(&self) -> String {
        ID.into()
    }
    fn text<'a>(&'a self, ctx: &'a Ctx<'a, H>, req: &'a TextRequest) -> Fut<'a, TextOut> {
        Box::pin(async move {
            let url = format!("https://{HOST}/api/v1/chat/completions");
            let r = Route {
                provider: ID,
                capability: CAP_TEXT,
                url: &url,
                secret: SECRET,
                pinned: self.pinned,
            };
            wire::text(ctx, r, req).await
        })
    }
}
