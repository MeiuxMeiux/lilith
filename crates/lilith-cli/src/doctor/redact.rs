//! Redaction for `doctor bundle` (card W6-03a). Every text that enters a bundle passes
//! [`text`]: emails, bearer/cookie/token values, `key=value` pairs whose key looks
//! secret, 32+ char hex/base64 runs, and vault fingerprints beyond their last four.
//! It over-redacts by design; a lost diagnostic is cheaper than a leaked secret.

#[path = "redact_json.rs"]
mod json;
#[path = "redact_scan.rs"]
mod scan;
pub use json::value;

pub const MARK: &str = "[redacted]";

/// Key words whose value is never copied (matched as a substring of the lowercased key).
#[rustfmt::skip]
const SECRET_KEYS: &[&str] = &[
    "token", "secret", "passw", "passphrase", "cookie", "session", "auth", "key",
    "credential", "signature", "sig", "bearer",
];

/// Redact a whole multi-line text, line by line.
pub fn text(s: &str) -> String {
    let mut out: Vec<String> = s.lines().map(line).collect();
    if s.ends_with('\n') {
        out.push(String::new());
    }
    out.join("\n")
}

fn norm(k: &str) -> String {
    let t = k.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    t.to_ascii_lowercase()
}

pub(super) fn secret_key(k: &str) -> bool {
    let k = norm(k);
    !k.is_empty() && SECRET_KEYS.iter().any(|s| k.contains(s))
}

pub(super) fn fp_key(k: &str) -> bool {
    let k = norm(k);
    k == "fp" || k.contains("fingerprint")
}

pub(super) fn last4(v: &str) -> String {
    let core: Vec<char> = v.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let tail: String = core[core.len().saturating_sub(4)..].iter().collect();
    format!("****{tail}")
}

/// One line. A `cookie:` header loses everything after its name.
pub fn line(l: &str) -> String {
    let low = l.to_ascii_lowercase();
    if let Some(i) = low.find("cookie:") {
        return format!("{} {MARK}", &l[..i + "cookie:".len()]);
    }
    let mut out = String::with_capacity(l.len());
    // What the previous word asked for: 1 = redact this word, 2 = keep last four.
    let mut pending = 0u8;
    for (i, w) in l.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let (word, next) = word(w, pending);
        pending = next;
        out.push_str(&word);
    }
    out
}

/// One space-free word plus what it asks of the next word.
fn word(w: &str, pending: u8) -> (String, u8) {
    if w.is_empty() {
        return (String::new(), pending);
    }
    match pending {
        // `token = abc`: a lone separator passes the request on.
        _ if pending > 0 && w.chars().all(|c| c == '=' || c == ':') => return (w.into(), pending),
        // An auth scheme (`Bearer`, `Basic`) is not the secret: redact the next word too.
        1 => return (MARK.into(), u8::from(secret_key(w) || norm(w) == "basic")),
        2 => return (last4(w), 0),
        _ => {}
    }
    let w = scan::userinfo(w);
    if is_email(&w) {
        return ("[email]".into(), 0);
    }
    let (s, next, touched) = scan::pairs(&w);
    if !touched && fp_key(&w) {
        return (scan::runs(&s), 2);
    }
    // A bare secret-ish word (`secret`, `token`, `Bearer`) hides the word after it.
    let next = if touched {
        next
    } else {
        u8::from(secret_key(&w))
    };
    (scan::runs(&s), next)
}

fn is_email(w: &str) -> bool {
    let Some((user, host)) = w.split_once('@') else {
        return false;
    };
    let ok = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    let user = user.trim_start_matches(|c: char| !ok(c));
    !user.is_empty()
        && user.chars().last().is_some_and(ok)
        && host.split('.').filter(|p| !p.is_empty()).count() >= 2
}
