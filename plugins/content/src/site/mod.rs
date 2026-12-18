//! DS-06 site chrome from the content plugin's settings (latest revision, edited in the
//! plugin settings auto-form): `identity`, `nav`, `footer`, `socials`, `contact`, `seo`,
//! plus `unconfirmed`, a list of field paths (`contact.phone`, `socials.tiktok`, ...)
//! that never render publicly. Every reader trims; empty or unconfirmed = absent.
//! [`chrome`] turns the settings into the skin's page [`Chrome`](lilith_skin::render::Chrome).

mod contact;
mod ld;

pub use ld::{chrome, jsonld};
use serde_json::Value;

/// Social platforms in footer and `sameAs` order: (settings key, label).
pub const PLATFORMS: &[(&str, &str)] = &[
    ("instagram", "Instagram"),
    ("tiktok", "TikTok"),
    ("soundcloud", "SoundCloud"),
    ("mixcloud", "Mixcloud"),
    ("youtube", "YouTube"),
    ("spotify", "Spotify"),
    ("apple_music", "Apple Music"),
    ("bandcamp", "Bandcamp"),
    ("beatport", "Beatport"),
    ("twitch", "Twitch"),
    ("facebook", "Facebook"),
    ("x", "X"),
];
/// Longest value read from any field (chars); longer values are cut, never rendered whole.
pub const MAX_FIELD: usize = 400;

/// Parsed content settings (any JSON; a bad document is the empty one).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings(Value);

impl Settings {
    pub fn parse(json: &str) -> Self {
        Self(serde_json::from_str(json).unwrap_or(Value::Null))
    }

    pub fn from_value(v: Value) -> Self {
        Self(v)
    }

    /// True when `path` (`section.key`) is listed in `unconfirmed`.
    pub fn unconfirmed(&self, path: &str) -> bool {
        let list = self.0.get("unconfirmed").and_then(Value::as_array);
        list.into_iter().flatten().any(|v| v.as_str() == Some(path))
    }

    /// The trimmed public value at `section.key`: None when missing, empty or unconfirmed.
    pub fn get(&self, path: &str) -> Option<String> {
        let (sec, key) = path.split_once('.')?;
        let v = self.0.get(sec)?.get(key)?.as_str()?;
        let v: String = v
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_FIELD)
            .collect();
        let v = v.trim();
        (!v.is_empty() && !self.unconfirmed(path)).then(|| v.to_string())
    }

    /// The slugs in the comma separated `nav.<k>` list, trimmed, slashes dropped.
    fn slugs(&self, k: &str) -> Vec<String> {
        let raw = self
            .0
            .get("nav")
            .and_then(|n| n.get(k))
            .and_then(Value::as_str);
        let parts = raw
            .unwrap_or("")
            .split(',')
            .map(|s| s.trim().trim_matches('/'));
        parts
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }

    /// The menu (slug, title) with `nav.hidden` slugs dropped and `nav.order` slugs
    /// first, in that order; the rest keep the menu order. Lists are comma separated.
    pub fn nav(&self, menu: Vec<(String, String)>) -> Vec<(String, String)> {
        let (order, hidden) = (self.slugs("order"), self.slugs("hidden"));
        let mut items: Vec<_> = menu
            .into_iter()
            .filter(|(s, _)| !hidden.contains(s))
            .collect();
        let rank = |s: &String| order.iter().position(|o| o == s).unwrap_or(usize::MAX);
        items.sort_by_key(|(s, _)| rank(s)); // stable: unranked keep the menu order
        items
    }

    /// Footer links as (title, `/slug`): the `nav.footer` slugs, in that order, that are
    /// menu pages (hidden from the header nav or not); unknown slugs link nothing.
    pub fn footer(&self, menu: Vec<(String, String)>) -> Vec<(String, String)> {
        let pick = |s: String| {
            menu.iter()
                .find(|(m, _)| *m == s)
                .map(|(m, t)| (t.clone(), format!("/{m}")))
        };
        self.slugs("footer").into_iter().filter_map(pick).collect()
    }

    /// Confirmed social links as (label, URL), https only: keys listed in `socials.order`
    /// (an array, set by drag in the admin) first, the rest in [`PLATFORMS`] order.
    pub fn socials(&self) -> Vec<(String, String)> {
        let order = self.0.get("socials").and_then(|s| s.get("order"));
        let order = order.and_then(Value::as_array).into_iter().flatten();
        let order: Vec<&str> = order.filter_map(Value::as_str).collect();
        let mut keys: Vec<_> = PLATFORMS.iter().collect();
        keys.sort_by_key(|(k, _)| order.iter().position(|o| o == k).unwrap_or(usize::MAX));
        let pairs = keys.into_iter().filter_map(|(k, label)| {
            let url = self.get(&format!("socials.{k}"))?;
            url.starts_with("https://")
                .then(|| (label.to_string(), url))
        });
        pairs.collect()
    }
}
