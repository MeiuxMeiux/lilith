//! Report-a-problem no-JS form: the server half of the `report` island (W7-05d). The
//! form posts the same multipart body the island does (title, body, kind, page_url,
//! repeated `shot`, the bot fields) to `/p/tickets/new`. Without JS the kind is picked
//! by which submit button is pressed (`name=kind`): no native radio or select. With JS
//! the island mounts on `[data-island=report]` and takes over. Every value is escaped;
//! page_url must be an own-origin path or it is omitted.
use super::url::{esc, safe_src};
use super::SkinHtml;

/// Where the form posts; equals the island's `NEW`.
pub const REPORT_ACTION: &str = "/p/tickets/new";
/// Longest title in chars (mirrors plugins/tickets check.rs `TITLE_MAX`).
pub const REPORT_TITLE_MAX: usize = 120;
/// Longest body in chars (mirrors plugins/tickets check.rs `BODY_MAX`).
pub const REPORT_BODY_MAX: usize = 8000;
/// Image types a shot may be (mirrors the island's file input `accept`).
pub const REPORT_ACCEPT: &str = "image/png,image/jpeg,image/webp";
/// The island's kinds (report-form.js `KINDS`).
pub const REPORT_KINDS: &[(&str, &str)] =
    &[("bug", "Bug"), ("question", "Question"), ("idea", "Idea")];

/// Bot-check hidden fields as handed out by `GET /p/tickets/new` (`fields`). The
/// honeypot `website` is always rendered empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotFields {
    /// `_t`: signed issue time.
    pub t: String,
    /// `_n`: single-use nonce.
    pub n: String,
    /// `_pc`: proof-of-work answer slot, when the check asks for one.
    pub pc: Option<String>,
}

/// One report form. `csrf` is set for a signed-in caller; `kinds` is (value, label);
/// `title`/`body` refill a refused no-JS submit (escaped; empty = blank form).
#[derive(Debug, Clone)]
pub struct ReportForm<'a> {
    pub fields: BotFields,
    pub csrf: Option<String>,
    pub page_url: String,
    pub kinds: &'a [(&'a str, &'a str)],
    pub title: String,
    pub body: String,
}

fn hidden(name: &str, value: &str) -> String {
    format!(
        "<input type=\"hidden\" name=\"{name}\" value=\"{}\">",
        esc(value)
    )
}

/// An own-origin path (`/x`, never `//x`, no scheme); anything else is refused.
fn own_path(u: &str) -> Option<String> {
    safe_src(u).filter(|p| p.starts_with('/'))
}

fn kinds(ks: &[(&str, &str)]) -> String {
    let b: String = ks
        .iter()
        .map(|(v, l)| {
            format!(
                "<button type=\"submit\" class=\"li-report-send\" name=\"kind\" value=\"{}\">{}</button>",
                esc(v),
                esc(l)
            )
        })
        .collect();
    format!(
        "<fieldset class=\"li-report-kinds\"><legend>Send as</legend><div class=\"li-report-row\">{b}</div></fieldset>"
    )
}

/// Render the no-JS report form (escaped, no inline script or style).
pub fn render_report_form(f: &ReportForm) -> SkinHtml {
    let mut h = format!(
        "<form method=\"post\" enctype=\"multipart/form-data\" action=\"{REPORT_ACTION}\" class=\"li-report\" data-island=\"report\">"
    );
    h += &hidden("_t", &f.fields.t);
    h += &hidden("_n", &f.fields.n);
    if let Some(pc) = &f.fields.pc {
        h += &hidden("_pc", pc);
    }
    if let Some(c) = &f.csrf {
        h += &hidden("csrf", c);
    }
    if let Some(p) = own_path(&f.page_url) {
        h += &hidden("page_url", &p);
    }
    h += "<label class=\"li-report-trap\" aria-hidden=\"true\">Website \
          <input name=\"website\" value=\"\" tabindex=\"-1\" autocomplete=\"off\"></label>";
    h += &format!(
        "<label class=\"li-report-field\"><span>Title</span>\
         <input name=\"title\" value=\"{}\" required maxlength=\"{REPORT_TITLE_MAX}\"></label>",
        esc(&f.title)
    );
    h += &format!(
        "<label class=\"li-report-field\"><span>What happened?</span>\
         <textarea name=\"body\" required maxlength=\"{REPORT_BODY_MAX}\" rows=\"5\">{}</textarea></label>",
        esc(&f.body)
    );
    h += &format!(
        "<label class=\"li-report-field\"><span>Screenshots (up to 3)</span>\
         <input type=\"file\" name=\"shot\" accept=\"{REPORT_ACCEPT}\" multiple></label>"
    );
    h += &kinds(f.kinds);
    SkinHtml::new(h + "</form>")
}

/// The line above the form on the no-JS page: a filed number, a held post (its line in
/// words, a status like `Sent`) or a refusal in words (an alert).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportNote {
    Sent(u64),
    Held(String),
    Refused(String),
}

/// The no-JS report page body: heading, the note (if any, escaped) and the form.
pub fn render_report_page(f: &ReportForm, note: Option<&ReportNote>) -> SkinHtml {
    let note = match note {
        Some(ReportNote::Sent(n)) => {
            format!("<p class=\"li-report-note\" role=\"status\">Report #{n} received</p>")
        }
        Some(ReportNote::Held(w)) => {
            format!("<p class=\"li-report-note\" role=\"status\">{}</p>", esc(w))
        }
        Some(ReportNote::Refused(w)) => {
            format!("<p class=\"li-report-note\" role=\"alert\">{}</p>", esc(w))
        }
        None => String::new(),
    };
    let form = render_report_form(f);
    SkinHtml::new(format!(
        "<section class=\"li-report-page\"><h1>Report a problem</h1>{note}{}</section>",
        form.as_str()
    ))
}
