//! W7-05g page text: refusal codes in words, and the `?from=`/`?sent=` query.

use axum::http::Uri;

/// The held note: the post was kept for a person to read (nothing is filed until then).
pub const HELD: &str = "Received, awaiting review. A person reads it before it is filed.";

/// A refusal code in words for the page (unknown codes get a generic line).
pub fn words(code: &str) -> &'static str {
    match code {
        "bot" => "We could not tell you apart from a bot. Please wait a moment and send again.",
        "csrf" => "Your session check failed. Reload the page and send again.",
        "slow_down" => "Too many reports at once. Please wait a little and send again.",
        "empty" => "Please fill in both the title and what happened.",
        "too_long" => "The title or description is too long.",
        "bad_text" => "The report holds characters we cannot accept.",
        "bad_kind" => "Please pick Bug, Question or Idea to send.",
        "too_many_shots" => "Attach at most three screenshots.",
        "too_large" => "The report or a screenshot is too large.",
        "bad_image" => "A screenshot is not a PNG, JPEG or WebP image.",
        "too_big_pixels" => "A screenshot is too large in pixels; send a smaller one.",
        "busy" => "We are busy reading screenshots. Please wait a moment and send again.",
        "bad_url" => "The page address could not be used.",
        "over_quota" => "Screenshot storage is full; send the report without screenshots.",
        "bad_form" => "The form arrived broken. Reload the page and send again.",
        _ => "Something went wrong on our side. Please try again later.",
    }
}

/// `?from=` (form-decoded) and `?sent=` (digits only) from the query.
pub(super) fn query(uri: &Uri) -> (Option<String>, Option<u64>) {
    let (mut from, mut sent) = (None, None);
    for kv in uri.query().unwrap_or("").split('&') {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        match k {
            "from" => from = decode(v),
            "sent" if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
                sent = v.parse().ok();
            }
            _ => {}
        }
    }
    (from, sent)
}

/// `application/x-www-form-urlencoded` value decoding; `None` on a bad escape or UTF-8.
fn decode(v: &str) -> Option<String> {
    let (b, mut out, mut i) = (v.as_bytes(), Vec::with_capacity(v.len()), 0);
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = v
                    .get(i + 1..i + 3)
                    .filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}
