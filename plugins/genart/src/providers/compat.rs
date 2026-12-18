//! Generic OpenAI-compatible adapter: base URL from config, capability `genart:compat`.
//! The base URL's host must be listed for `genart:compat` under the manifest's
//! `[egress]` (and the host's egress registry); otherwise `Ctx` refuses and audits
//! before anything is sent. No model-list endpoint is assumed: prices come from the
//! pinned table the product configures, so an unpinned model is refused.

use lilith_sdk::caps::Ctx;

use super::price::Pinned;
use super::wire::{self, Route};
use super::{Fut, GenError, ImageOut, ImageProvider, ImageRequest, TextOut, TextProvider};
use super::{TextRequest, CAP_COMPAT};

/// Vault name; its value is the raw API key (sent as `Bearer <key>`).
pub const SECRET: &str = "compat_api_key";

/// An OpenAI-compatible endpoint, e.g. base `https://llm.nocturne.example/v1`.
#[derive(Debug, Clone)]
pub struct Compat {
    base: String,
    id: String,
    pub pinned: &'static [Pinned],
}

impl Compat {
    /// `base` must be `https://<host>[/path]`; the provider id is `compat:<host>`.
    pub fn new(base: &str, pinned: &'static [Pinned]) -> Result<Self, GenError> {
        let rest = base
            .strip_prefix("https://")
            .ok_or_else(|| GenError::Config("compat base URL must be https".into()))?;
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if host.is_empty() || host.contains('@') {
            return Err(GenError::Config(
                "compat base URL needs a plain host".into(),
            ));
        }
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            id: format!("compat:{}", host.to_ascii_lowercase()),
            pinned,
        })
    }

    fn route<'a>(&'a self, url: &'a str) -> Route<'a> {
        Route {
            provider: &self.id,
            capability: CAP_COMPAT,
            url,
            secret: SECRET,
            pinned: self.pinned,
        }
    }
}

impl<H> TextProvider<H> for Compat {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn text<'a>(&'a self, ctx: &'a Ctx<'a, H>, req: &'a TextRequest) -> Fut<'a, TextOut> {
        Box::pin(async move {
            let url = format!("{}/chat/completions", self.base);
            wire::text(ctx, self.route(&url), req).await
        })
    }
}

impl<H> ImageProvider<H> for Compat {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn image<'a>(&'a self, ctx: &'a Ctx<'a, H>, req: &'a ImageRequest) -> Fut<'a, ImageOut> {
        Box::pin(async move {
            let url = format!("{}/images/generations", self.base);
            wire::image(ctx, self.route(&url), req).await
        })
    }
}
