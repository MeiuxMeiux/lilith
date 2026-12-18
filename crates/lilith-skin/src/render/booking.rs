//! Booking request form (DS-14): five steps (what, when, where, you, review) as
//! fieldsets `#book-step-N`. Without JS the steps are pages of one form (CSS `:target`
//! shows one, "Next" links move on) and it posts form-encoded to [`BOOK_ACTION`]; choice
//! fields are plain text inputs and the date/times typed (`YYYY-MM-DD`, `HH:MM`). The
//! `booking` island fills the bot fields, swaps in chips, the day grid and time picker,
//! and posts JSON. No native checkbox/radio/select/date/time control, no inline style.
use serde::{Deserialize, Serialize};

use super::url::esc;
use field::field;
pub use field::BOOK_FIELDS;

#[path = "booking_field.rs"]
mod field;
#[path = "booking_icons.rs"]
mod icons;

/// Where the form posts (the intake plugin's public request route).
pub const BOOK_ACTION: &str = "/p/intake/request";
/// Longest label.
pub const BOOK_LABEL_MAX: usize = 80;

const STEPS: [&str; 5] = ["What", "When", "Where", "You", "Review"];

/// An admin override for one field: switch it off (never a required one) or relabel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookField {
    pub key: String,
    #[serde(default = "on")]
    pub on: bool,
    #[serde(default)]
    pub label: Option<String>,
    /// Replace the default choice chips (only on fields that have choices).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<String>>,
}

/// Most chips an override may list.
pub const BOOK_CHOICES_MAX: usize = 12;

impl BookField {
    /// Choices only on a field that has them: 1..=12, each non-blank, short, no `|`.
    fn choices_ok(&self, has: bool) -> bool {
        self.choices.as_ref().is_none_or(|c| {
            has && (1..=BOOK_CHOICES_MAX).contains(&c.len())
                && c.iter().all(|x| {
                    !x.trim().is_empty() && !x.contains('|') && x.chars().count() <= BOOK_LABEL_MAX
                })
        })
    }
}

fn on() -> bool {
    true
}

/// The form block: optional title, field overrides; `budget` is off unless turned on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BookingForm {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub fields: Vec<BookField>,
    /// DS-112: a small line icon on each choice chip whose words match one (off by default).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub icons: bool,
}

impl BookingForm {
    /// Every override names a known field, labels are short, no required field is off.
    pub fn ok(&self) -> bool {
        let t = self.title.as_ref().is_none_or(|t| t.chars().count() <= 300);
        t && self.fields.len() <= BOOK_FIELDS.len()
            && self.fields.iter().all(|f| {
                BOOK_FIELDS
                    .iter()
                    .any(|d| d.0 == f.key && (f.on || !d.3) && f.choices_ok(!d.4.is_empty()))
                    && f.label
                        .as_ref()
                        .is_none_or(|l| l.chars().count() <= BOOK_LABEL_MAX)
            })
    }

    /// The live fields in order: (key, label, step, required, choices).
    pub fn live(&self) -> Vec<(&'static str, String, u8, bool, String)> {
        let pick = |k: &str| self.fields.iter().find(|f| f.key == k);
        BOOK_FIELDS
            .iter()
            .filter(|d| pick(d.0).map_or(d.0 != "budget", |f| f.on))
            .map(|d| {
                let label = pick(d.0).and_then(|f| f.label.clone());
                let label = label.filter(|l| !l.trim().is_empty()).unwrap_or(d.1.into());
                let ch = pick(d.0).and_then(|f| f.choices.as_ref());
                let ch = ch.map_or_else(|| d.4.to_string(), |c| c.join("|"));
                (d.0, label, d.2, d.3, ch)
            })
            .collect()
    }

    /// The whole form (escaped); a bad block renders nothing (the caller placeholders).
    pub fn html(&self) -> String {
        if !self.ok() {
            return String::new();
        }
        let live = self.live();
        let mut h = format!("<form class=\"li-book\" method=\"post\" action=\"{BOOK_ACTION}\" data-island=\"booking\" novalidate>");
        if let Some(t) = self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            h += &format!("<h2>{}</h2>", esc(t));
        }
        h += "<input type=\"hidden\" name=\"source\" value=\"site:book\">";
        h += "<span data-li-bot=\"request\" hidden></span>"; // bot fields + back, per response
        h += "<div class=\"li-hp\" aria-hidden=\"true\"><label>Leave empty <input type=\"text\" name=\"website\" tabindex=\"-1\" autocomplete=\"off\"></label></div>";
        h += "<p class=\"li-book-error\" role=\"alert\" hidden></p>";
        for (i, name) in STEPS.iter().enumerate() {
            let n = i + 1;
            h += &format!("<fieldset class=\"li-book-step\" id=\"book-step-{n}\" data-step=\"{n}\"><legend><span>Step {n} of 5</span> {name}</legend>");
            for f in live.iter().filter(|f| usize::from(f.2) == n) {
                h += &field(f, self.icons);
            }
            if n == 2 {
                h += "<p class=\"li-book-tz\" data-tz>Times are local to the event.</p>";
            }
            if n < 5 {
                h += &format!(
                    "<a class=\"li-book-next\" href=\"#book-step-{}\">Next</a>",
                    n + 1
                );
            } else {
                h += "<p class=\"li-book-note\">This sends a request. Nothing is booked until it is confirmed by mail.</p>";
                h += "<button type=\"submit\" class=\"li-book-send\">Send request</button>";
            }
            h += "</fieldset>";
        }
        h += "<section class=\"li-book-sent\" id=\"book-sent\" tabindex=\"-1\" hidden><h2>Request sent, not yet confirmed</h2><p>Thanks. A copy is on its way to your inbox. You will hear back by mail with a yes, a no or a question.</p></section>";
        h + "</form>"
    }
}
