//! Hermes: the update channel. A release publishes `manifest.json` plus
//! `manifest.json.sig` (base64 Ed25519 over [`SIG_PREFIX`] + the raw bytes).
//! Clients embed public keys only; with no key, updates are off ([`Error::NoKeys`]).
//! Order: signature on raw bytes first, then parse, channel, expiry, version;
//! [`Manifest::offer`] then refuses rollbacks and enforces `min_from`;
//! [`rollout::in_rollout`] buckets an install into the rollout percent.
//! [`stage()`] writes a checked download as a new file (`.part` -> hard link).
//! [`Manifest::bundle`] picks the Hearth parts (tray, lilithd, tunnel) from one manifest.
//! [`head::check`] HEADs every download after a release (via lilith-egress).

pub mod bundle;
mod error;
#[cfg(feature = "egress")]
pub mod head;
mod manifest;
pub mod rollout;
mod stage;
mod verify;
mod version;

pub use bundle::Bundle;
pub use ed25519_dalek::VerifyingKey;
pub use error::Error;
pub use manifest::{Asset, Manifest, Offer};
pub use stage::stage;
pub use verify::{parse_key, verify};
pub use version::Version;

/// Signed together with the manifest bytes so the signature cannot be reused elsewhere.
pub const SIG_PREFIX: &str = "lilith-manifest-v1\n";
