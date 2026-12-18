//! Contact form (DS-20): name, email, optional phone and subject, message. It posts
//! form-encoded to [`CONTACT_ACTION`] with no JS; the answer is a `303` back to the page,
//! `#contact-sent` (the `:target` section) or `?contact_error=<status>#contact`. The
//! submission lands as a thread in the block's mailbox (a local part; none = catch-all).
//! Field overrides reuse [`BookField`]: switch an optional field off or on, relabel.
//! No native choice control, no inline style; text escaped.
use serde::{Deserialize, Serialize};

pub use super::booking::BookField;
use super::url::esc;

/// Where the form posts (the intake plugin's public contact route).
pub const CONTACT_ACTION: &str = "/p/intake/contact";
/// Longest label or button text.
pub const CONTACT_LABEL_MAX: usize = 80;
/// Longest mailbox local part.
pub const MAILBOX_MAX: usize = 64;

/// `(key, default label, required, on by default, input type)`; `area` = a textarea.
pub const CONTACT_FIELDS: [(&str, &str, bool, bool, &str); 5] = [
    ("name", "Your name", false, true, "text"),
    ("email", "Your email", true, true, "email"),
    ("phone", "Phone", false, false, "tel"),
    ("subject", "Subject", false, true, "text"),
    ("message", "Message", true, true, "area"),
];

/// The form block: title, intro, target mailbox, field overrides, button and thanks text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ContactForm {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub intro: Option<String>,
    /// Mailbox local part (`booking` for booking@<domain>); none = the catch-all.
    #[serde(default)]
    pub mailbox: Option<String>,
    #[serde(default)]
    pub fields: Vec<BookField>,
    #[serde(default)]
    pub button: Option<String>,
    #[serde(default)]
    pub sent: Option<String>,
}

/// A mailbox local part: 1..=64 of `a-z 0-9 . _ -`.
pub fn mailbox_ok(m: &str) -> bool {
    (1..=MAILBOX_MAX).contains(&m.len())
        && m.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn short(t: &Option<String>, max: usize) -> bool {
    t.as_ref().is_none_or(|t| t.chars().count() <= max)
}

impl ContactForm {
    /// Known fields only, no required field off, short texts, a valid mailbox.
    pub fn ok(&self) -> bool {
        let texts = short(&self.title, 300) && short(&self.intro, 600) && short(&self.sent, 300);
        texts
            && short(&self.button, CONTACT_LABEL_MAX)
            && self.mailbox.as_deref().is_none_or(mailbox_ok)
            && self.fields.len() <= CONTACT_FIELDS.len()
            && self.fields.iter().all(|f| {
                CONTACT_FIELDS
                    .iter()
                    .any(|d| d.0 == f.key && (f.on || !d.2))
                    && short(&f.label, CONTACT_LABEL_MAX)
            })
    }

    /// The live fields in order: (key, label, required, input type).
    pub fn live(&self) -> Vec<(&'static str, String, bool, &'static str)> {
        let pick = |k: &str| self.fields.iter().find(|f| f.key == k);
        CONTACT_FIELDS
            .iter()
            .filter(|d| pick(d.0).map_or(d.3, |f| f.on || d.2))
            .map(|d| {
                let label = pick(d.0).and_then(|f| f.label.clone());
                let label = label.filter(|l| !l.trim().is_empty()).unwrap_or(d.1.into());
                (d.0, label, d.2, d.4)
            })
            .collect()
    }

    /// The whole form (escaped); a bad block renders nothing (the caller placeholders).
    pub fn html(&self) -> String {
        if !self.ok() {
            return String::new();
        }
        let txt = |t: &Option<String>| t.clone().filter(|t| !t.trim().is_empty());
        let mut h = format!("<form class=\"li-contact\" id=\"contact\" method=\"post\" action=\"{CONTACT_ACTION}\">");
        if let Some(t) = txt(&self.title) {
            h += &format!("<h2>{}</h2>", esc(&t));
        }
        if let Some(t) = txt(&self.intro) {
            h += &format!("<p class=\"li-contact-intro\">{}</p>", esc(&t));
        }
        h += "<input type=\"hidden\" name=\"source\" value=\"site:contact\">";
        h += "<span data-li-bot=\"contact\" hidden></span>"; // bot fields + back, per response
        if let Some(m) = &self.mailbox {
            h += &format!("<input type=\"hidden\" name=\"box\" value=\"{}\">", esc(m));
        }
        h += "<div class=\"li-hp\" aria-hidden=\"true\"><label>Leave empty <input type=\"text\" name=\"website\" tabindex=\"-1\" autocomplete=\"off\"></label></div>";
        h += "<p class=\"li-contact-error\" role=\"alert\" hidden></p>";
        for (key, label, req, ty) in self.live() {
            h += &field(key, &label, req, ty);
        }
        let b = txt(&self.button).unwrap_or("Send message".into());
        h += &format!(
            "<button type=\"submit\" class=\"li-contact-send\">{}</button>",
            esc(&b)
        );
        let s = txt(&self.sent)
            .unwrap_or("Thanks. Your message is in; you will hear back by mail.".into());
        h += &format!("<section class=\"li-contact-sent\" id=\"contact-sent\" tabindex=\"-1\" hidden><h2>Message sent</h2><p>{}</p></section>", esc(&s));
        h + "</form>"
    }
}

/// One labelled input or textarea (`required` marks it; the server checks again).
fn field(key: &str, label: &str, req: bool, ty: &str) -> String {
    let r = if req { " required" } else { "" };
    let auto = match key {
        "name" => " autocomplete=\"name\"",
        "email" => " autocomplete=\"email\"",
        "phone" => " autocomplete=\"tel\"",
        _ => "",
    };
    let input = match ty {
        "area" => format!("<textarea name=\"{key}\" rows=\"6\" maxlength=\"3000\"{r}></textarea>"),
        _ => format!("<input type=\"{ty}\" name=\"{key}\" maxlength=\"200\"{auto}{r}>"),
    };
    format!(
        "<label class=\"li-field li-contact-{key}\"><span>{}</span>{input}</label>",
        esc(label)
    )
}
