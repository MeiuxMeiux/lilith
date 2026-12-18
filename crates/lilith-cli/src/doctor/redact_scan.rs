//! Token scanning for `doctor bundle` redaction (SEC-REDACT-KV). A space-free token is
//! scanned on a delimiter set, not as one word: every `=`/`:` pair whose key looks secret
//! loses its value (quotes, commas, brackets, `&` all end a key or value), URL userinfo
//! is dropped, and secret-shaped runs are cut out wherever they sit, key half included.
//!
//! Run rule: a run of `[A-Za-z0-9+/_-]` (plus trailing `=` padding) of 32+ chars is
//! redacted; shorter runs stay (versions, short commit SHAs, UUID-less ids). A full
//! 40-hex SHA looks exactly like a key, so it goes too. A long lowercase path
//! (`/srv/...`, every `/` segment under 16 chars, no upper case or `+`) stays readable.

use super::{fp_key, last4, secret_key, MARK};

/// Characters that end a value (a key ends at any non-key character).
const VAL_END: &str = "\"'`,;&{}[]()<>|\t ";

fn key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_-.".contains(&b)
}

fn opener(b: u8) -> bool {
    b"\"'`[(".contains(&b)
}

/// `scheme://user:pass@host` -> `scheme://[redacted]@host`.
pub(super) fn userinfo(w: &str) -> String {
    let Some(i) = w.find("://") else {
        return w.into();
    };
    let start = i + 3;
    let end = w[start..]
        .find(['/', '?', '#'])
        .map_or(w.len(), |j| start + j);
    match w[start..end].rfind('@') {
        Some(at) => format!("{}{MARK}{}", &w[..start], &w[start + at..]),
        None => w.into(),
    }
}

/// The key word right before byte `i` (a `=` or `:`), skipping closing quotes.
fn key_before(w: &str, i: usize) -> &str {
    let b = w.as_bytes();
    let mut e = i;
    while e > 0 && b"\"'`".contains(&b[e - 1]) {
        e -= 1;
    }
    let mut s = e;
    while s > 0 && key_byte(b[s - 1]) {
        s -= 1;
    }
    &w[s..e]
}

/// Mask the value of every secret (or fingerprint) keyed pair in `w`. Returns the text,
/// what the next word must do (1 redact, 2 last four) and whether anything was masked.
pub(super) fn pairs(w: &str) -> (String, u8, bool) {
    let b = w.as_bytes();
    let (mut out, mut last, mut i) = (String::with_capacity(w.len()), 0, 0);
    let (mut pending, mut touched) = (0u8, false);
    while i < b.len() {
        if b[i] != b'=' && b[i] != b':' {
            i += 1;
            continue;
        }
        let k = key_before(w, i);
        let want = match () {
            _ if fp_key(k) => 2,
            _ if secret_key(k) => 1,
            _ => 0,
        };
        let mut s = i + 1;
        while want > 0 && s < b.len() && (opener(b[s]) || b[s] == b'=' || b[s] == b':') {
            s += 1;
        }
        let e = w[s..]
            .find(|c| VAL_END.contains(c))
            .map_or(w.len(), |j| s + j);
        if want == 0 || s == e {
            touched |= want > 0;
            pending = if want > 0 && e == b.len() { want } else { 0 };
            i += 1;
            continue;
        }
        out.push_str(&w[last..s]);
        match want {
            2 => out.push_str(&last4(&w[s..e])),
            _ => out.push_str(MARK),
        }
        (last, i, touched, pending) = (e, e, true, 0);
    }
    out.push_str(&w[last..]);
    (out, pending, touched)
}

fn run_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "+/_-".contains(c)
}

fn path_like(run: &str) -> bool {
    run.contains('/')
        && !run
            .chars()
            .any(|c| c.is_ascii_uppercase() || c == '+' || c == '=')
        && run.split('/').all(|seg| seg.len() < 16)
}

/// Replace each secret-shaped run (see the module rule) with [`MARK`].
pub(super) fn runs(w: &str) -> String {
    let mut out = String::with_capacity(w.len());
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut String| {
        match cur.len() >= 32 && !path_like(cur) {
            true => out.push_str(MARK),
            false => out.push_str(cur),
        }
        cur.clear();
    };
    for (i, c) in w.char_indices() {
        // `=` is base64 padding (part of the run) only when no run char follows it.
        let pad = || !w[i..].trim_start_matches('=').starts_with(run_char);
        if (run_char(c) && !cur.ends_with('=')) || (c == '=' && !cur.is_empty() && pad()) {
            cur.push(c);
        } else {
            flush(&mut cur, &mut out);
            match run_char(c) {
                true => cur.push(c),
                false => out.push(c),
            }
        }
    }
    flush(&mut cur, &mut out);
    out
}
