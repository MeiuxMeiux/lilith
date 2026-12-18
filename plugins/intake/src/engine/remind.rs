//! Reminders (BK-08), the pure half: which reminder window is open for a booking, the
//! compiled-in mail templates (a product may override each one), `{key}` filling, and
//! the owner's daily digest. Nothing here sends; the host mails what it is handed.

use jiff::tz::TimeZone;

use super::zone::local;
use super::Result;

const HOUR_MS: i64 = 3_600_000;

/// Default templates; the first line is `subject: ...`.
pub const REMIND: &str = include_str!("../../templates/booking/mail/remind.txt");
pub const EXPIRED: &str = include_str!("../../templates/booking/mail/expired.txt");
pub const DIGEST: &str = include_str!("../../templates/booking/mail/digest.txt");

/// One mail ready for the mailer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub subject: String,
    pub body: String,
}

/// The reminder to send now: the nearest window that is open (`start - h <= now < start`),
/// unless it already went out. A missed earlier window is never sent late.
pub fn due(start_ms: i64, hours: &[u32], now: i64, sent: &[u32]) -> Option<u32> {
    let h = hours
        .iter()
        .copied()
        .filter(|&h| h > 0 && start_ms - i64::from(h) * HOUR_MS <= now && now < start_ms)
        .min()?;
    (!sent.contains(&h)).then_some(h)
}

/// The template for `kind` ("remind" | "expired" | "digest"): the product's own when it
/// gave a non-blank one, else the default.
pub fn template<'a>(kind: &str, product: Option<&'a str>) -> &'a str {
    match product {
        Some(p) if !p.trim().is_empty() => p,
        _ => match kind {
            "expired" => EXPIRED,
            "digest" => DIGEST,
            _ => REMIND,
        },
    }
}

fn put(tpl: &str, vars: &[(&str, &str)], one_line: bool) -> String {
    let mut out = String::with_capacity(tpl.len());
    let mut rest = tpl;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let key = tail[1..].find('}').map(|j| &tail[1..=j]);
        match key.and_then(|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| (k, v))) {
            Some((_, v)) if one_line => out.push_str(&v.replace(['\r', '\n'], " ")),
            Some((_, v)) => out.push_str(&v.replace('\r', "")),
            None => {
                out.push('{');
                rest = &tail[1..];
                continue;
            }
        }
        rest = &tail[key.map_or(0, str::len) + 2..];
    }
    out + rest
}

/// Split off the `subject:` line, then replace each `{key}` with its value (plain text;
/// unknown keys stay as written; values never expand again; no newline in the subject).
pub fn fill(tpl: &str, vars: &[(&str, &str)]) -> Mail {
    let (first, body) = tpl.split_once('\n').unwrap_or((tpl, ""));
    match first.strip_prefix("subject:") {
        Some(s) => Mail {
            subject: put(s.trim(), vars, true),
            body: put(body, vars, false),
        },
        None => Mail {
            subject: String::new(),
            body: put(tpl, vars, false),
        },
    }
}

/// One line of the owner's digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestItem {
    pub start_ms: i64,
    pub name: String,
    pub status: String,
}

/// The owner's day: one line per booking in venue wall time, earliest first.
pub fn digest(day: &str, items: &[DigestItem], tz: &TimeZone, tpl: &str) -> Result<Mail> {
    let mut v: Vec<&DigestItem> = items.iter().collect();
    v.sort_by_key(|i| i.start_ms);
    let mut lines = Vec::with_capacity(v.len());
    for i in v {
        let t = local(i.start_ms, tz)?.strftime("%H:%M").to_string();
        lines.push(format!("{t}  {}  ({})", i.name, i.status));
    }
    let body = if lines.is_empty() {
        "Nothing booked.".to_string()
    } else {
        lines.join("\n")
    };
    let count = items.len().to_string();
    Ok(fill(
        tpl,
        &[("day", day), ("count", &count), ("lines", &body)],
    ))
}
