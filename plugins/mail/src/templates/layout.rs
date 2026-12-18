//! Generated template source: email-safe table layout with inline CSS, and the
//! plain-text twin. `inner` is already a chain of escaped context lookups; colors are
//! `c.*` lookups (validated `#rrggbb`); links are `h[i]|safe` lookups
//! (scheme-checked and attribute-escaped in Rust, see `text::esc_attr`); the text twin
//! uses the raw `hr[i]`, auto-escaped then decoded like all text.

use super::MailBlock;

const HEAD: &str = concat!(
    "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">",
    "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">",
    "<meta name=\"color-scheme\" content=\"light dark\">",
    "<meta name=\"supported-color-schemes\" content=\"light dark\">",
    "<title>{{ subject }}</title></head>\n",
    "<body style=\"margin:0;padding:0;width:100%;background-color:{{ c.bg }};\">\n",
    "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" ",
    "style=\"background-color:{{ c.bg }};\"><tr><td align=\"center\" style=\"padding:24px 12px;\">\n",
    "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" ",
    "style=\"max-width:600px;background-color:{{ c.surface }};border:1px solid {{ c.border }};",
    "border-radius:8px;\"><tr><td style=\"padding:32px 24px;font-family:{{ font }};",
    "font-size:16px;line-height:1.5;color:{{ c.on_surface }};\">\n",
);

const FOOT: &str = concat!(
    "</td></tr></table>\n",
    "<p style=\"margin:16px 0 0;font-family:{{ font }};font-size:12px;color:{{ c.muted }};\">",
    "{{ v[\"product\"] }}</p>\n",
    "</td></tr></table>\n</body></html>\n",
);

pub fn wrap_html(body: &str) -> String {
    format!("{HEAD}{body}{FOOT}")
}

pub fn wrap_text(body: &str) -> String {
    format!("{body}--\n{{{{ v[\"product\"] }}}}\n")
}

/// HTML for one block. `href` is the index into `h` for buttons.
pub fn html(b: &MailBlock, inner: &str, href: usize) -> String {
    match b {
        MailBlock::Heading(_) => format!(
            "<h1 style=\"margin:0 0 16px;font-size:24px;line-height:1.25;\
             color:{{{{ c.on_surface }}}};\">{inner}</h1>\n"
        ),
        MailBlock::Paragraph(_) => format!("<p style=\"margin:0 0 16px;\">{inner}</p>\n"),
        MailBlock::Button { .. } => format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
             style=\"margin:8px 0 24px;\"><tr><td style=\"background-color:{{{{ c.accent }}}};\
             border-radius:6px;\"><a href=\"{{{{ h[{href}]|safe }}}}\" style=\"display:inline-block;\
             padding:12px 20px;color:{{{{ c.on_accent }}}};text-decoration:none;\
             font-weight:600;\">{inner}</a></td></tr></table>\n"
        ),
        MailBlock::Divider => "<hr style=\"border:0;border-top:1px solid {{ c.border }};\
             margin:24px 0;\">\n"
            .to_string(),
        MailBlock::Small(_) => format!(
            "<p style=\"margin:0 0 12px;font-size:13px;color:{{{{ c.muted }}}};\">{inner}</p>\n"
        ),
    }
}

/// Plain-text twin of one block, followed by a blank line.
pub fn text(b: &MailBlock, inner: &str, href: usize) -> String {
    match b {
        MailBlock::Heading(_) => format!("# {inner}\n\n"),
        MailBlock::Paragraph(_) | MailBlock::Small(_) => format!("{inner}\n\n"),
        MailBlock::Button { .. } => format!("{inner}: {{{{ hr[{href}] }}}}\n\n"),
        MailBlock::Divider => "----\n\n".to_string(),
    }
}
