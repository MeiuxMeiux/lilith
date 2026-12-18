//! ImageRouter: images via its OpenAI-compatible generations endpoint; model list with
//! a per-image price (fixed `value`, or a `range` whose max is used: upper bound).

use lilith_sdk::caps::Ctx;
use serde_json::Value;

use super::models::ListSource;
use super::price::{usd_nano, Pinned, Price, PINNED};
use super::wire::{self, Route};
use super::{Fut, ImageOut, ImageProvider, ImageRequest, BEARER_REF, CAP_IMAGE};

pub const HOST: &str = "api.imagerouter.io";
pub const ID: &str = "imagerouter";
/// Vault name; its value is the raw API key (sent as `Bearer <key>`).
pub const SECRET: &str = "imagerouter_api_key";

/// The ImageRouter image adapter.
#[derive(Debug, Clone, Copy)]
pub struct ImageRouter {
    pub pinned: &'static [Pinned],
}

impl Default for ImageRouter {
    fn default() -> Self {
        Self { pinned: PINNED }
    }
}

impl ImageRouter {
    /// `GET /v1/models`.
    pub fn list_source(&self) -> ListSource {
        ListSource {
            provider: ID.into(),
            url: format!("https://{HOST}/v1/models"),
            headers: vec![("Authorization".into(), format!("{BEARER_REF}{SECRET}"))],
            parse,
        }
    }
}

/// Accepts `{"<id>": {"pricing": ..}}` or `{"data": [{"id", "pricing": ..}]}`;
/// pricing is `{"value": usd}` or `{"range": {"max": usd}}`. Unpriced models are left out.
pub fn parse(v: &Value) -> Vec<(String, Price)> {
    let entries: Vec<(String, &Value)> = match (v["data"].as_array(), v.as_object()) {
        (Some(rows), _) => rows
            .iter()
            .filter_map(|m| Some((m["id"].as_str()?.to_string(), m)))
            .collect(),
        (None, Some(map)) => map.iter().map(|(k, m)| (k.clone(), m)).collect(),
        _ => Vec::new(),
    };
    entries
        .into_iter()
        .filter_map(|(id, m)| {
            let p = &m["pricing"];
            let usd = if p["value"].is_null() {
                &p["range"]["max"]
            } else {
                &p["value"]
            };
            let per_image = usd_nano(usd)?;
            Some((
                id,
                Price {
                    per_image,
                    ..Price::default()
                },
            ))
        })
        .collect()
}

impl<H> ImageProvider<H> for ImageRouter {
    fn id(&self) -> String {
        ID.into()
    }
    fn image<'a>(&'a self, ctx: &'a Ctx<'a, H>, req: &'a ImageRequest) -> Fut<'a, ImageOut> {
        Box::pin(async move {
            let url = format!("https://{HOST}/v1/openai/images/generations");
            let r = Route {
                provider: ID,
                capability: CAP_IMAGE,
                url: &url,
                secret: SECRET,
                pinned: self.pinned,
            };
            wire::image(ctx, r, req).await
        })
    }
}
