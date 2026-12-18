//! Caps and guards. Over a cap is a typed error, never a silent truncation.

use crate::{Error, Result};

pub const TITLE_MAX: usize = 120;
pub const BODY_MAX: usize = 8000;
pub const COMMENT_MAX: usize = 4000;
pub const USER_AGENT_MAX: usize = 300;
pub const URL_MAX: usize = 2048;
/// Largest screenshot accepted, in bytes.
pub const ATTACH_MAX_BYTES: usize = 4 * 1024 * 1024;
pub const ATTACH_MAX_COUNT: usize = 3;
/// Largest screenshot accepted, in pixels (width * height), checked from the header
/// before any pixel buffer exists (SEC-T1; the media default is 40 MP).
pub const SHOT_MAX_PIXELS: u64 = 16_000_000;

/// A one-line field (title, user agent): no control characters at all.
pub fn line(field: &'static str, v: &str, max: usize, required: bool) -> Result<()> {
    if v.chars().any(char::is_control) {
        return Err(Error::Control { field });
    }
    cap(field, v, max, required)
}

/// A plain-text block (body, comment): newlines and tabs allowed, other controls not.
pub fn text(field: &'static str, v: &str, max: usize) -> Result<()> {
    if v.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(Error::Control { field });
    }
    cap(field, v, max, true)
}

fn cap(field: &'static str, v: &str, max: usize, required: bool) -> Result<()> {
    if required && v.trim().is_empty() {
        return Err(Error::Empty { field });
    }
    let got = v.chars().count();
    if got > max {
        return Err(Error::TooLong { field, got, max });
    }
    Ok(())
}

/// Validate the product origin: `http(s)://host[:port]`, lowercase, no path.
pub fn origin(o: &str) -> Result<String> {
    let rest = o
        .strip_prefix("https://")
        .or_else(|| o.strip_prefix("http://"))
        .ok_or(Error::BadOrigin("scheme must be http or https"))?;
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':');
    if rest.is_empty() || !rest.chars().all(ok) {
        return Err(Error::BadOrigin(
            "host only: letters, digits, '.', '-', ':'",
        ));
    }
    Ok(o.to_ascii_lowercase())
}

/// A page URL must sit on our own origin: exactly the origin, or the origin
/// followed by '/', '?' or '#'. `javascript:`, other origins, userinfo tricks
/// (`https://ours@theirs`) and protocol-relative forms all fail the prefix test.
/// An own path (`/docs/a?x`, what the report form sends) resolves against the origin;
/// `//host` is not a path. Returns the URL to store.
pub fn page_url(origin: &str, url: &str) -> Result<String> {
    if url.len() > URL_MAX {
        return Err(Error::BadUrl("longer than 2048 bytes"));
    }
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(Error::BadUrl("whitespace, control or backslash"));
    }
    if url.starts_with('/') && !url.starts_with("//") {
        let full = format!("{origin}{url}");
        if full.len() > URL_MAX {
            return Err(Error::BadUrl("longer than 2048 bytes"));
        }
        return Ok(full);
    }
    let n = origin.len();
    let head = url.get(..n).ok_or(Error::BadUrl("not our origin"))?;
    if !head.eq_ignore_ascii_case(origin) {
        return Err(Error::BadUrl("not our origin"));
    }
    match url.as_bytes().get(n) {
        None | Some(b'/' | b'?' | b'#') => Ok(url.to_owned()),
        Some(_) => Err(Error::BadUrl("not our origin")),
    }
}
