//! Which answers count, and as what. Pure: request head + answer status/type in, a
//! [`Hit`] (or nothing) out. Only GET page answers (HTML, 200 or 404) outside the
//! admin, plugin and API paths count; HEAD, prefetch and bots never do. GPC or DNT
//! makes the hit anonymous: it adds to the day's anonymous total and nothing else.
//! Staff, preview and curtain checks need sessions, so the host makes them.

use axum::http::{header, HeaderMap, Method};

/// Paths that are never pages.
const SKIP: [&str; 7] = [
    "/admin",
    "/p/",
    "/api/",
    "/auth",
    "/setup",
    "/.well-known",
    "/hooks",
];
/// User-agent marks of crawlers, fetchers and headless browsers (lowercase).
const BOTS: [&str; 14] = [
    "bot",
    "crawl",
    "spider",
    "slurp",
    "curl",
    "wget",
    "python",
    "headless",
    "preview",
    "monitor",
    "lighthouse",
    "externalhit",
    "http-client",
    "scan",
];
/// The path a 404 is counted under (never the asked path: no table stuffing).
pub const NOT_FOUND: &str = "(404)";

/// One counted view. `ip` and `ua` only feed the in-memory uniques hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: String,
    pub ref_host: String,
    pub device: &'static str,
    pub country: String,
    /// GPC or DNT: only the day's anonymous total moves.
    pub anon: bool,
    pub ip: String,
    pub ua: String,
}

fn head(h: &HeaderMap, name: impl header::AsHeaderName) -> &str {
    h.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}

/// Is this request a bot by its head (UA marks, or no Accept-Language at all)?
pub fn is_bot(h: &HeaderMap) -> bool {
    let ua = head(h, header::USER_AGENT).to_ascii_lowercase();
    ua.is_empty()
        || head(h, header::ACCEPT_LANGUAGE).is_empty()
        || BOTS.iter().any(|b| ua.contains(b))
}

/// A speculative load (`Sec-Purpose`/`Purpose`/`X-Moz: prefetch`).
pub fn is_prefetch(h: &HeaderMap) -> bool {
    ["sec-purpose", "purpose", "x-moz"]
        .iter()
        .any(|n| head(h, *n).to_ascii_lowercase().contains("prefetch"))
}

/// The hit for one answered request, or `None` when it does not count.
pub fn classify(m: &Method, path: &str, h: &HeaderMap, status: u16, ctype: &str) -> Option<Hit> {
    if *m != Method::GET || !matches!(status, 200 | 404) || !ctype.starts_with("text/html") {
        return None;
    }
    if SKIP.iter().any(|p| path.starts_with(p)) || is_prefetch(h) || is_bot(h) {
        return None;
    }
    let path = match status {
        404 => NOT_FOUND.to_string(),
        _ => path.chars().take(200).collect(),
    };
    let ua = head(h, header::USER_AGENT);
    Some(Hit {
        path,
        ref_host: ref_host(head(h, header::REFERER), head(h, header::HOST)),
        device: device(ua),
        country: country(head(h, header::ACCEPT_LANGUAGE)),
        anon: head(h, "sec-gpc").trim() == "1" || head(h, "dnt").trim() == "1",
        ip: String::new(),
        ua: ua.to_string(),
    })
}

/// The referring host only (lowercase, no port, no path); "" for none, our own host
/// or anything that is not a plain host name.
pub fn ref_host(referer: &str, own: &str) -> String {
    let rest = referer
        .strip_prefix("https://")
        .or_else(|| referer.strip_prefix("http://"))
        .unwrap_or("");
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = auth
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    let host = host.to_ascii_lowercase();
    let own = own.split(':').next().unwrap_or("").to_ascii_lowercase();
    let ok = host.len() <= 100
        && host.contains('.')
        && host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
    match ok && host != own {
        true => host,
        false => String::new(),
    }
}

/// desktop | mobile | tablet, from the user agent.
pub fn device(ua: &str) -> &'static str {
    let ua = ua.to_ascii_lowercase();
    if ua.contains("ipad") || ua.contains("tablet") {
        "tablet"
    } else if ua.contains("mobi") || ua.contains("iphone") || ua.contains("android") {
        "mobile"
    } else {
        "desktop"
    }
}

/// The region of the first Accept-Language tag (`en-GB` -> `GB`), else "unknown".
pub fn country(al: &str) -> String {
    let first = al.split([',', ';']).next().unwrap_or("").trim();
    match first.split(['-', '_']).nth(1) {
        Some(r) if r.len() == 2 && r.bytes().all(|c| c.is_ascii_alphabetic()) => {
            r.to_ascii_uppercase()
        }
        _ => "unknown".into(),
    }
}
