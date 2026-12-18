//! The artist brief (DS-56): the `[artist]` table of a `lilith new --brief` file fills the
//! kit's `{{fill:<field>}}` markers. What the brief leaves out stays a marker, `lilith kit
//! check` lists it, and the content plugin keeps a page holding one in draft. The brief
//! holds no secrets: the booking mailbox is a NAME; keys go in the vault panel.

use serde::Deserialize;
use std::collections::BTreeMap;

/// Start of every placeholder; `{{fill:<field>}}` in full.
pub const MARKER: &str = "{{fill:";

/// Share hosts per embed provider, mirrored from the content plugin's registry (DS-05);
/// tests/kit_brief.rs keeps the two equal.
pub const EMBED_HOSTS: &[(&str, &[&str])] = &[
    (
        "soundcloud",
        &["soundcloud.com", "www.soundcloud.com", "m.soundcloud.com"],
    ),
    (
        "youtube",
        &[
            "youtube.com",
            "www.youtube.com",
            "m.youtube.com",
            "youtu.be",
        ],
    ),
    (
        "mixcloud",
        &["mixcloud.com", "www.mixcloud.com", "m.mixcloud.com"],
    ),
    ("spotify", &["open.spotify.com"]),
    ("bandcamp", &["bandcamp.com"]),
];

/// `[artist]` in the brief. Unknown keys are refused (no token or password field fits).
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artist {
    pub title: Option<String>,
    pub tagline: Option<String>,
    #[serde(default)]
    pub bio: Vec<String>,
    #[serde(default)]
    pub socials: BTreeMap<String, String>,
    #[serde(default)]
    pub mixes: Vec<Mix>,
    #[serde(default)]
    pub press: Vec<Quote>,
    pub booking_mailbox: Option<String>,
    pub coin_slug: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mix {
    pub title: String,
    pub url: String,
    pub length: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub quote: String,
    pub source: String,
}

/// The provider id whose share host `url` uses (https only, a path after the host).
pub fn provider(url: &str) -> Option<&'static str> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let ok = !path.is_empty() && url.bytes().all(|b| b.is_ascii_graphic() && b != b'"');
    EMBED_HOSTS
        .iter()
        .find(|(_, h)| ok && h.contains(&host.as_str()))
        .map(|(id, _)| *id)
}

fn word(s: &str) -> bool {
    let first = s.bytes().next().is_some_and(|b| b.is_ascii_lowercase());
    first
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Check `a` and that it rides with the artist kit. Err is a usage message.
pub fn take(a: Option<Artist>, kit: Option<&str>) -> Result<Option<Artist>, String> {
    let Some(a) = a else { return Ok(None) };
    if kit != Some("artist") {
        return Err("the brief's [artist] table needs kit = \"artist\"".into());
    }
    let plain = |s: &String| s.chars().all(|c| !c.is_control() || c == '\n');
    let mut texts: Vec<&String> = a.title.iter().chain(&a.tagline).chain(&a.bio).collect();
    texts.extend(a.press.iter().flat_map(|q| [&q.quote, &q.source]));
    texts.extend(
        a.mixes
            .iter()
            .flat_map(|m| [&m.title].into_iter().chain(&m.length).chain(&m.genres)),
    );
    if let Some(t) = texts.into_iter().find(|t| !plain(t) || t.contains(MARKER)) {
        return Err(format!(
            "artist brief: {t:?} holds a control character or a marker"
        ));
    }
    if let Some(m) = a.mixes.iter().find(|m| provider(&m.url).is_none()) {
        let known: Vec<&str> = EMBED_HOSTS.iter().map(|(id, _)| *id).collect();
        let known = known.join(", ");
        return Err(format!(
            "mix {:?}: {:?} is not an https share URL of {known}",
            m.title, m.url
        ));
    }
    for (k, v) in &a.socials {
        let url_ok =
            v.starts_with("https://") && v.bytes().all(|b| b.is_ascii_graphic() && b != b'"');
        if !word(k) || !url_ok {
            return Err(format!("socials.{k}: use a lowercase key and an https URL"));
        }
    }
    if let Some(m) = a.booking_mailbox.as_ref().filter(|m| !word(m)) {
        return Err(format!(
            "booking_mailbox {m:?}: a mailbox NAME like \"booking\"; keys go in the vault panel"
        ));
    }
    if let Some(c) = a.coin_slug.as_ref().filter(|c| !c.is_empty() && !word(c)) {
        return Err(format!("coin_slug {c:?}: use [a-z][a-z0-9-]*"));
    }
    Ok(Some(a))
}
