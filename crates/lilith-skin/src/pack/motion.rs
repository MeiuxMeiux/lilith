//! `[motion_preset]` in skin.toml: the flavor's motion picked by tokens, never code.
//! `heading` is the hero `<h1>` chain, `subheading` the page-title `<h1>` chain (only when the
//! block sets no effect of its own), `reveal` the reveal kind, `stagger_ms` the reveal step,
//! `transition` the page transition in ms. Chains use the existing li-textfx effects only.
//! The table is lifted out of skin.toml before the manifest parse (`motion` stays the level).
use crate::SkinError;
use serde::{Deserialize, Serialize};

/// The li-textfx registry (`ui/kit/textfx`), exactly; nothing else is accepted.
pub const EFFECTS: [&str; 7] = [
    "type", "scramble", "cascade", "wipe", "dissolve", "glitch", "dust",
];
pub const REVEALS: [&str; 3] = ["rise", "fade", "none"];
pub const MAX_CHAIN: usize = 3;
pub const MAX_STAGGER_MS: u32 = 400;
/// A page transition longer than this stalls clicks (motion map G8).
pub const MAX_TRANSITION_MS: u32 = 600;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Preset {
    pub heading: String,
    pub subheading: String,
    pub reveal: String,
    pub stagger_ms: u32,
    pub transition: Option<u32>,
}

impl Default for Preset {
    /// Neutral: no chains, the kit's rise reveal at 70 ms, the skin's own transition timing.
    fn default() -> Self {
        Self {
            heading: String::new(),
            subheading: String::new(),
            reveal: "rise".into(),
            stagger_ms: 70,
            transition: None,
        }
    }
}

fn bad(msg: String) -> SkinError {
    SkinError::BadManifest(format!("motion_preset: {msg}"))
}

/// A chain like `wipe+dust`: known effects only, no repeats, at most [`MAX_CHAIN`].
pub fn check_chain(field: &str, chain: &str) -> Result<(), SkinError> {
    if chain.is_empty() {
        return Ok(());
    }
    let parts: Vec<&str> = chain.split('+').collect();
    if parts.len() > MAX_CHAIN {
        return Err(bad(format!(
            "{field} chain has {} effects, max {MAX_CHAIN}",
            parts.len()
        )));
    }
    for (i, p) in parts.iter().enumerate() {
        if !EFFECTS.contains(p) {
            return Err(bad(format!("{field}: unknown effect '{p}'")));
        }
        if parts[..i].contains(p) {
            return Err(bad(format!("{field}: '{p}' repeated")));
        }
    }
    Ok(())
}

impl Preset {
    pub fn validate(&self) -> Result<(), SkinError> {
        check_chain("heading", &self.heading)?;
        check_chain("subheading", &self.subheading)?;
        if !REVEALS.contains(&self.reveal.as_str()) {
            return Err(bad(format!(
                "reveal '{}' must be rise|fade|none",
                self.reveal
            )));
        }
        if self.stagger_ms > MAX_STAGGER_MS {
            return Err(bad(format!("stagger_ms max {MAX_STAGGER_MS}")));
        }
        match self.transition {
            Some(t) if t > MAX_TRANSITION_MS => {
                Err(bad(format!("transition max {MAX_TRANSITION_MS} ms")))
            }
            _ => Ok(()),
        }
    }

    /// Custom properties the islands read, appended to the compiled skin sheet. Only values
    /// that differ from neutral are written (islands fall back to the same defaults), so a
    /// skin without a preset adds no bytes.
    pub fn css(&self) -> String {
        let d = Self::default();
        let mut v = Vec::new();
        for (k, chain) in [("heading", &self.heading), ("subheading", &self.subheading)] {
            if !chain.is_empty() {
                v.push(format!("--li-fx-{k}:\"{chain}\""));
            }
        }
        if self.reveal != d.reveal {
            v.push(format!("--li-reveal:{}", self.reveal));
        }
        if self.stagger_ms != d.stagger_ms {
            v.push(format!("--li-stagger:{}ms", self.stagger_ms));
        }
        if let Some(t) = self.transition {
            v.push(format!("--li-motion-page:{t}ms"));
        }
        if v.is_empty() {
            return String::new();
        }
        format!(":root{{{}}}", v.join(";"))
    }
}

/// Split skin.toml into (the text without `[motion_preset]`, the checked preset).
/// No table = the neutral preset and the text untouched.
pub fn split(text: &str) -> Result<(String, Preset), SkinError> {
    let mut doc: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| SkinError::BadManifest(e.to_string()))?;
    let Some(v) = doc.remove("motion_preset") else {
        return Ok((text.to_string(), Preset::default()));
    };
    let p: Preset = v
        .try_into()
        .map_err(|e: toml::de::Error| bad(e.to_string()))?;
    p.validate()?;
    let rest = toml::to_string(&doc).map_err(|e| SkinError::BadManifest(e.to_string()))?;
    Ok((rest, p))
}
