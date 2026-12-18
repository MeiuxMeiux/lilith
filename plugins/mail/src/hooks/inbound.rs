//! Postmark inbound mail -> `mail_inbox` (admin inbox). The text part is kept as plain
//! text; the HTML part is reduced to text by [`super::strip`] and the raw HTML dropped.
//! Retries are idempotent on Postmark's `MessageID`. Then [`crate::boxes::receive`] routes
//! the same delivery to its address (thread, message, attachments); unrouted mail stays here.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::Value;

use super::{strip, Reply};

/// Longest stored body (bytes, each part); the rest is cut at a char boundary.
pub const TEXT_CAP: usize = 64 * 1024;
const FIELD_CAP: usize = 998;

/// Keep one inbound message (in `mail_inbox`).
pub fn store<H>(ctx: &Ctx<'_, H>, v: &Value, now_ms: i64) -> Result<Reply, CapError> {
    let Some(id) = v["MessageID"].as_str().filter(|s| !s.is_empty()) else {
        return Ok(Reply::BadRequest);
    };
    let field = |k: &str| clip(&one_line(v[k].as_str().unwrap_or_default()), FIELD_CAP);
    let from = field("From");
    let to = field("To");
    let subject = field("Subject");
    let text = clip(v["TextBody"].as_str().unwrap_or_default(), TEXT_CAP);
    let html_text = clip(
        &strip::to_text(v["HtmlBody"].as_str().unwrap_or_default()),
        TEXT_CAP,
    );
    ctx.execute(
        "INSERT INTO mail_inbox (provider_id, from_addr, to_addr, subject, text_body,
            html_text, received_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (provider_id) DO NOTHING",
        &[
            &clip(id, FIELD_CAP),
            &from,
            &to,
            &subject,
            &text,
            &html_text,
            &now_ms,
        ],
    )?;
    let pid = clip(id, FIELD_CAP);
    let row: Vec<(i64,)> = ctx.all("SELECT id FROM mail_inbox WHERE provider_id = ?1", &[&pid])?;
    let inbox_id = row.first().map(|r| r.0);
    crate::boxes::receive(ctx, v, inbox_id, (&text, &html_text), now_ms)?;
    Ok(Reply::Accepted)
}

/// Flatten control characters to spaces (header fields are one line).
pub fn one_line(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Cut `s` to at most `cap` bytes at a char boundary.
pub fn clip(s: &str, cap: usize) -> String {
    if s.len() <= cap {
        return s.to_string();
    }
    let mut end = cap;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}
