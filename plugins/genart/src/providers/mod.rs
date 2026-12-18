//! Provider layer (card G9-01). Adapters build an [`HttpRequest`] and parse the
//! response; [`call::send`] is the one path to the network: price known -> estimate ->
//! `Ctx::http` (grant + host check, then the host's `lilith-egress`) -> hash-only log.
//!
//! - Keys: `Authorization: Bearer lilith-secret-ref:<name>` (a manifest `secrets` name;
//!   the vault holds the raw key); the host swaps it inside the vault boundary (V2-07d).
//!   The plugin never sees a key.
//! - Prices: [`price::lookup`] (today's model snapshot, then the pinned table). No price
//!   means [`GenError::UnknownPrice`] before any egress call.
//! - Model lists: [`models::list`] fetches at most once per provider per UTC day.
//! - Paid capabilities ride the host ledger; its default ZeroCap refuses every call.

pub mod call;
pub mod compat;
pub mod imagerouter;
pub mod models;
pub mod openrouter;
pub mod price;
mod wire;

use std::future::Future;
use std::pin::Pin;

use lilith_sdk::caps::{CapError, Ctx};

pub use lilith_sdk::caps::HttpRequest;
pub use price::{Estimate, Price};

/// Model-list fetches (free).
pub const CAP_MODELS: &str = "genart:models";
/// Text completions (paid).
pub const CAP_TEXT: &str = "genart:text";
/// Image generations (paid).
pub const CAP_IMAGE: &str = "genart:image";
/// Generic OpenAI-compatible endpoints (paid; host must be under `[egress]`).
pub const CAP_COMPAT: &str = "genart:compat";
/// Header-value marker the host resolves to a vault secret.
pub const SECRET_REF: &str = "lilith-secret-ref:";
/// `Authorization` value the host sends as `Bearer <raw key>` (V2-07d); the vault holds
/// the raw key only.
pub const BEARER_REF: &str = "Bearer lilith-secret-ref:";

/// One text request. `at_ms` is the caller's clock (logged, picks the UTC day).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRequest {
    pub model: String,
    pub prompt: String,
    pub max_tokens: u32,
    pub at_ms: i64,
}

/// One image request (`n` images of `size`, e.g. `1024x1024`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRequest {
    pub model: String,
    pub prompt: String,
    pub size: String,
    pub n: u32,
    pub at_ms: i64,
}

/// Generated text plus the estimate it ran under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextOut {
    pub text: String,
    pub estimate: Estimate,
}

/// Generated images: base64 payloads or provider URLs, as returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageOut {
    pub images: Vec<Image>,
    pub estimate: Estimate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    B64(String),
    Url(String),
}

/// Why a provider call did not produce output.
#[derive(Debug, thiserror::Error)]
pub enum GenError {
    /// No price for this model: refused before any egress call.
    #[error("{provider}: no price for model {model}; refused before sending")]
    UnknownPrice { provider: String, model: String },
    /// Refused by grants/egress/ledger, or the host port failed.
    #[error(transparent)]
    Cap(#[from] CapError),
    /// The provider answered with an error status.
    #[error("{provider}: http {status}")]
    Status { provider: String, status: u16 },
    /// The provider's answer did not have the expected shape.
    #[error("{provider}: unexpected response: {why}")]
    Shape { provider: String, why: String },
    /// Bad adapter configuration (e.g. a compat base URL that is not https).
    #[error("config: {0}")]
    Config(String),
}

/// Boxed provider future (not `Send`: a tx-bound `Ctx` is single-threaded).
pub type Fut<'a, T> = Pin<Box<dyn Future<Output = Result<T, GenError>> + 'a>>;

/// A text model provider. Generic over the host's secret handle type.
pub trait TextProvider<H> {
    /// Stable provider id (`openrouter`, `compat:<host>`), used in logs and snapshots.
    fn id(&self) -> String;
    fn text<'a>(&'a self, ctx: &'a Ctx<'a, H>, req: &'a TextRequest) -> Fut<'a, TextOut>;
}

/// An image model provider.
pub trait ImageProvider<H> {
    fn id(&self) -> String;
    fn image<'a>(&'a self, ctx: &'a Ctx<'a, H>, req: &'a ImageRequest) -> Fut<'a, ImageOut>;
}
