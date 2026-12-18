//! Download gating. A track offers up to three files: the stream (AAC, always open to
//! whoever may see the track), a lossy download and a lossless download. Each download
//! names the entitlement feature that unlocks it; the caller answers "does this viewer
//! hold feature X" (credits plugin `entitled`), so this crate stays free of plugins.

use super::{AudioError, AudioResult};

/// Which file of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    Stream,
    Download,
    Lossless,
}

/// One downloadable file: its manifest key and the feature that unlocks it.
/// `feature: None` is an explicit free download; a feature that is empty is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gated {
    pub key: String,
    pub feature: Option<String>,
}

/// What a track offers. Missing tiers are simply not offered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offer {
    pub stream: Option<String>,
    pub download: Option<Gated>,
    pub lossless: Option<Gated>,
}

/// A granted file: serve `key` through the manifest, never a bucket URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub tier: Tier,
    pub key: String,
}

/// Decide whether the viewer may fetch `tier` of `offer`. `holds(feature)` answers
/// from live entitlement rows (a lapse or revoke must answer false).
pub fn gate(offer: &Offer, tier: Tier, holds: impl Fn(&str) -> bool) -> AudioResult<Download> {
    let gated = match tier {
        Tier::Stream => {
            let key = offer.stream.clone().ok_or(AudioError::Missing(tier))?;
            return Ok(Download { tier, key });
        }
        Tier::Download => offer.download.as_ref(),
        Tier::Lossless => offer.lossless.as_ref(),
    }
    .ok_or(AudioError::Missing(tier))?;
    if let Some(f) = &gated.feature {
        if f.is_empty() || !holds(f) {
            return Err(AudioError::NotEntitled {
                tier,
                feature: f.clone(),
            });
        }
    }
    Ok(Download {
        tier,
        key: gated.key.clone(),
    })
}
