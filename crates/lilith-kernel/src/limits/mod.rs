//! Rate limit and abuse primitives (card K1-09). In-memory only; no database, no
//! outbound HTTP.
//!
//! - [`RateLimit`]: token buckets keyed by salted-hashed client IP (IPv6 by /64) and,
//!   when an [`AccountId`] extension is present, by salted-hashed account id. Over the
//!   limit the layer answers 429 with `Retry-After`. Mount it with
//!   [`RateLimit::apply`] on product routes, then wrap them in `http::with_layers`.
//!   Behind a reverse proxy, [`RateLimit::with_proxies`] honours `X-Forwarded-For`
//!   from [`Proxies`] only (the one parser, shared with Anansi).
//! - [`FormGuard`]: honeypot field and time trap for public forms (stateless, MAC'd
//!   issue time).
//! - [`Pow`]: proof-of-work challenges: MAC'd, expiring, single-use, with a bounded
//!   replay set.
//!
//! Raw IPs are never stored or logged: every key is `sha256(domain | salt | value)`.
//! The [`Salt`] comes from the runtime ([`Salt::generate`]) or the caller (vault or
//! config), never a literal. All time comes from an injectable [`Clock`].

mod bucket;
mod clock;
mod form;
mod key;
#[cfg(feature = "server")]
mod layer;
mod pow;
mod proxy;
#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "server"))]
mod tests_layer;

pub use bucket::{Buckets, Limit};
pub use clock::{Clock, ManualClock, SystemClock};
pub use form::{FormGuard, FormReject};
pub use key::{Hashed, Salt};
#[cfg(feature = "server")]
pub use layer::{AccountId, RateLimit};
pub use pow::{solve, Pow, PowReject};
#[cfg(feature = "server")]
pub use proxy::forwarded;
pub use proxy::{BadProxy, Proxies};
