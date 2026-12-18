//! Subscribe call-to-action: a title, an intro, the consent note and one link to the
//! mail plugin's guarded signup page ([`SUBSCRIBE_PAGE`]`?list=<slug>`). The link, not an
//! inline form: the host's bot guard hands its single-use time token and nonce only to
//! that page, and site pages are cached, so an inline form here would post without them
//! and be dropped as a bot. Double opt-in happens there. No JS, no inline style, escaped.
use serde::{Deserialize, Serialize};

use super::url::esc;

/// The guarded signup page (mail plugin mount + form path).
pub const SUBSCRIBE_PAGE: &str = "/p/mail/lists/subscribe";
/// Longest list slug.
pub const LIST_MAX: usize = 64;
/// Longest button text.
pub const BUTTON_MAX: usize = 80;
/// Consent note when the block sets none.
pub const CONSENT_DEFAULT: &str = "We send one confirmation link first; nothing else \
arrives until you click it. Every message has a one-click unsubscribe.";

/// The block: list slug, title, intro, consent note and button text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Subscribe {
    pub list: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intro: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<String>,
}

/// A list slug: 1..=64 of `a-z 0-9 - _` (the mail plugin's own rule).
pub fn list_ok(s: &str) -> bool {
    (1..=LIST_MAX).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn short(t: &Option<String>, max: usize) -> bool {
    t.as_ref().is_none_or(|t| t.chars().count() <= max)
}

fn txt(t: &Option<String>) -> Option<&str> {
    t.as_deref().map(str::trim).filter(|t| !t.is_empty())
}

impl Subscribe {
    /// A valid slug and short texts.
    pub fn ok(&self) -> bool {
        list_ok(&self.list)
            && short(&self.title, 300)
            && short(&self.intro, 600)
            && short(&self.consent, 600)
            && short(&self.button, BUTTON_MAX)
    }

    /// The signup page link (slug is `a-z 0-9 - _`, so it needs no encoding).
    pub fn href(&self) -> String {
        format!("{SUBSCRIBE_PAGE}?list={}", self.list)
    }

    /// The consent note shown under the button.
    pub fn consent_text(&self) -> &str {
        txt(&self.consent).unwrap_or(CONSENT_DEFAULT)
    }

    /// The button text.
    pub fn button_text(&self) -> &str {
        txt(&self.button).unwrap_or("Subscribe")
    }

    /// The whole block (escaped); a bad block renders nothing (the caller placeholders).
    pub fn html(&self) -> String {
        if !self.ok() {
            return String::new();
        }
        let mut h = String::from("<section class=\"li-contact li-subscribe\">");
        if let Some(t) = txt(&self.title) {
            h += &format!("<h2>{}</h2>", esc(t));
        }
        if let Some(t) = txt(&self.intro) {
            h += &format!("<p class=\"li-contact-intro\">{}</p>", esc(t));
        }
        h += &format!(
            "<a class=\"li-contact-send li-subscribe-go\" href=\"{}\">{}</a>",
            esc(&self.href()),
            esc(self.button_text())
        );
        h += &format!(
            "<p class=\"li-subscribe-consent\">{}</p>",
            esc(self.consent_text())
        );
        h + "</section>"
    }
}
