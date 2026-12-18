//! Escaping and the URL allowlist.
//!
//! Browsers strip leading C0/space, drop tab/newline anywhere, read `\` as `/` and
//! resolve `//host` against the page's scheme. Instead of normalising like a browser
//! (and getting it subtly wrong) we refuse every URL that could be read as another
//! origin under any of those rules, in its raw form and in each percent-decoded form.

const SCHEMES: &[&str] = &["http", "https", "mailto", "tel", "sms"];
const MAX_LEN: usize = 2048;

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#x27;"),
            _ => o.push(c),
        }
    }
    o
}

fn hex(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

/// One round of percent-decoding (invalid escapes stay literal).
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let pair = match (b[i], b.get(i + 1), b.get(i + 2)) {
            (b'%', Some(&h), Some(&l)) => hex(h).zip(hex(l)),
            _ => None,
        };
        match pair {
            Some((h, l)) => {
                out.push(h << 4 | l);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(PartialEq)]
enum Kind {
    Relative,
    Scheme(String),
}

fn valid_scheme(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Classify one form of the URL; `None` = refuse. `raw` forbids any whitespace.
fn classify(u: &str, raw: bool) -> Option<Kind> {
    let ws = |c: char| c.is_whitespace() && (raw || u.starts_with(c));
    if u.chars().any(|c| c.is_control() || c == '\\' || ws(c)) || u.starts_with("//") {
        return None;
    }
    let head = &u[..u.find(['/', '?', '#']).unwrap_or(u.len())];
    match head.find(':') {
        None => Some(Kind::Relative),
        Some(i) => {
            let s = head[..i].to_ascii_lowercase();
            (valid_scheme(&s) && SCHEMES.contains(&s.as_str())).then_some(Kind::Scheme(s))
        }
    }
}

/// The kind every form agrees on, after checking the authority of http(s) URLs.
fn kind(u: &str) -> Option<Kind> {
    if u.is_empty() || u.len() > MAX_LEN {
        return None;
    }
    let k = classify(u, true)?;
    let mut form = u.to_string();
    for _ in 0..3 {
        let next = decode(&form);
        if next == form {
            break;
        }
        if classify(&next, false)? != k {
            return None;
        }
        form = next;
    }
    if let Kind::Scheme(s) = &k {
        let rest = &u[s.len() + 1..];
        if matches!(s.as_str(), "mailto" | "tel" | "sms") {
            return (!rest.is_empty() && !rest.starts_with('/')).then_some(k);
        }
        let rest = rest.strip_prefix("//")?;
        let auth = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
        // No userinfo (`ok.test@evil.test`) and no encoded host bytes at all.
        if auth.is_empty() || auth.contains(['@', '%']) {
            return None;
        }
    }
    Some(k)
}

/// Link allowlist: http(s) with a plain host, mailto, tel, sms, or a same-site relative URL.
pub fn safe_href(u: &str) -> Option<String> {
    kind(u).map(|_| u.to_string())
}

/// A same-site path: starts with one `/` (never `//host`) and passes [`safe_href`].
pub fn site_path(u: &str) -> bool {
    u.starts_with('/') && safe_href(u).is_some()
}

/// Images must be same-site relative (uploads are re-encoded and self-hosted).
pub fn safe_src(u: &str) -> Option<String> {
    (kind(u)? == Kind::Relative).then(|| u.to_string())
}
