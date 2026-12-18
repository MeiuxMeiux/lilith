//! Pure gating rules the host layer applies while the curtain is down: which lane a
//! request path takes, the preview cookie, and the robots answer. Fail closed: any
//! path that is not plainly one of the open shapes is curtained.

/// The preview cookie (host-only, Secure, HttpOnly, SameSite=Lax).
pub const COOKIE: &str = "__Host-lilith-curtain";
/// `X-Robots-Tag` on every answer while the curtain is down.
pub const NOINDEX: &str = "noindex, nofollow";
/// `/robots.txt` while the curtain is down.
pub const ROBOTS: &str = "User-agent: *\nDisallow: /\n";

/// What the host does with a request while the curtain is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// Admin, hooks, health, static code assets and the preview door pass untouched.
    Open,
    /// `/robots.txt` answers "disallow everything".
    Robots,
    /// Everything else: the teaser, unless a preview cookie or staff session lets it by.
    Curtained,
}

/// Prefixes (the path itself or anything under it) that stay open.
const OPEN_TREES: &[&str] = &[
    "/admin",
    "/assets",
    "/skin",
    "/fonts",
    "/vendor",
    "/.well-known/acme-challenge",
];
/// Exact paths that stay open.
const OPEN_EXACT: &[&str] = &["/health", "/healthz", "/version"];

/// The lane for `path` (the raw request path, no query). `hooks` lists the plugin ids
/// that mount a `hooks` tree (the host knows them at build time); `/p/<id>/hooks/..`
/// is open only for those, so a new plugin catch-all is never open by accident.
pub fn lane(path: &str, hooks: &[&str]) -> Lane {
    if path == "/robots.txt" {
        return Lane::Robots;
    }
    if !plain(path) {
        return Lane::Curtained;
    }
    let under = |p: &str| path == p || path.strip_prefix(p).is_some_and(|r| r.starts_with('/'));
    if OPEN_EXACT.contains(&path) || OPEN_TREES.iter().any(|p| under(p)) {
        return Lane::Open;
    }
    let segs: Vec<&str> = path.split('/').skip(1).collect();
    match segs.as_slice() {
        ["p", "curtain", "enter", t] if !t.is_empty() => Lane::Open,
        ["p", id, "hooks", rest @ ..]
            if hooks.contains(id) && !rest.is_empty() && !rest.contains(&"") =>
        {
            Lane::Open
        }
        _ => Lane::Curtained,
    }
}

/// A path with no encoding, dot segments, doubled or back slashes and only printable ASCII.
pub fn plain(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("//")
        && path
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'%' && b != b'\\')
        && path.split('/').all(|s| s != "." && s != "..")
}

/// The preview token from the request's `Cookie` header values, if any.
pub fn cookie_token<'a>(headers: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    headers
        .into_iter()
        .flat_map(|h| h.split(';'))
        .find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == COOKIE && is_token(v)).then_some(v)
        })
}

/// A well-formed token: 64 lower-case hex characters.
pub fn is_token(t: &str) -> bool {
    t.len() == 64
        && t.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The `Set-Cookie` value for a preview good for `max_age_s` seconds.
pub fn set_cookie(token: &str, max_age_s: i64) -> String {
    format!("{COOKIE}={token}; Path=/; Max-Age={max_age_s}; Secure; HttpOnly; SameSite=Lax")
}

/// A teaser slug: lower-case letters, digits and dashes, 1..=64, not starting with a dash.
pub fn is_slug(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
