//! Strict security headers, set on every response (including errors and 404s).
//! The CSP has no nonces and no 'unsafe-*' (one opt-in exception: [`ScriptEval`]):
//! scripts and styles come from 'self' only.
//! img-src alone also allows blob: (li-upload's local object-URL preview).
//! Per-route loosenings, all set by server code in response extensions (never by a
//! header a handler writes): [`FrameAncestors`], [`ScriptEval`], [`FrameSrc`], [`ScriptSrc`].

#[path = "frame_src.rs"]
mod frame_src;
use axum::{
    http::{header, HeaderName, HeaderValue},
    response::Response,
};
pub use frame_src::{FrameSrc, ScriptSrc, SiteSrc};

/// Content-Security-Policy: same-origin everything, no inline, no framing, no plugins.
pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; \
img-src 'self' blob:; font-src 'self'; connect-src 'self'; media-src 'self'; \
frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'self'";

/// HSTS: two years, subdomains included.
pub const HSTS: &str = "max-age=63072000; includeSubDomains";

/// Powerful features off unless a later card turns one on deliberately.
pub const PERMISSIONS_POLICY: &str = "accelerometer=(), camera=(), geolocation=(), \
gyroscope=(), magnetometer=(), microphone=(), payment=(), usb=(), interest-cohort=()";

const FIXED: [(HeaderName, &str); 8] = [
    (header::CONTENT_SECURITY_POLICY, CSP),
    (header::STRICT_TRANSPORT_SECURITY, HSTS),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::REFERRER_POLICY, "no-referrer"),
    (
        HeaderName::from_static("permissions-policy"),
        PERMISSIONS_POLICY,
    ),
    (
        HeaderName::from_static("cross-origin-opener-policy"),
        "same-origin",
    ),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        "same-origin",
    ),
    (header::X_FRAME_OPTIONS, "DENY"),
];

/// The one per-route loosening: an embed route puts this in its response extensions
/// to replace `frame-ancestors 'none'` (and drop X-Frame-Options). Sources are only
/// `'self'` or `https://host[:port]`; [`FrameAncestors::new`] refuses anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameAncestors(String);

pub(super) fn source_ok(s: &str) -> bool {
    let host = |h: &str| {
        let (name, port) = h.split_once(':').unwrap_or((h, "1"));
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            && !port.is_empty()
            && port.len() <= 5
            && port.bytes().all(|b| b.is_ascii_digit())
    };
    s == "'self'" || s.strip_prefix("https://").is_some_and(host)
}

impl FrameAncestors {
    /// `None` for an empty list or any source that is not `'self'`/`https://host[:port]`.
    pub fn new<S: AsRef<str>>(sources: &[S]) -> Option<Self> {
        let ok = !sources.is_empty() && sources.iter().all(|s| source_ok(s.as_ref()));
        ok.then(|| {
            Self(
                sources
                    .iter()
                    .map(|s| s.as_ref())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        })
    }

    /// The strict CSP with only `frame-ancestors` replaced.
    pub fn csp(&self) -> String {
        CSP.replace(
            "frame-ancestors 'none'",
            &format!("frame-ancestors {}", self.0),
        )
    }
}

/// A page that runs a vendored engine compiling code with `new Function` (li-viz:
/// butterchurn presets) puts this in its response extensions: on that response only,
/// `script-src` becomes `'self' 'unsafe-eval'` and `img-src` also takes `data:` (preset
/// textures are data: URIs). No inline script, no other origin. The host decides which
/// routes get it (lilithd: the Dantalion Listen page).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptEval;

/// The script-src a [`ScriptEval`] response carries.
pub const SCRIPT_EVAL: &str = "script-src 'self' 'unsafe-eval'";
/// The img-src a [`ScriptEval`] response carries.
pub const IMG_DATA: &str = "img-src 'self' blob: data:";

/// Overwrite the security headers on `res`; a handler cannot loosen them, except
/// frame-ancestors through a [`FrameAncestors`] and script eval through [`ScriptEval`].
pub async fn apply(mut res: Response) -> Response {
    let frame = res.extensions().get::<FrameAncestors>().cloned();
    let eval = res.extensions().get::<ScriptEval>().is_some();
    let mut csp = frame
        .as_ref()
        .map_or_else(|| CSP.to_string(), FrameAncestors::csp);
    if eval {
        csp = csp.replacen("script-src 'self'", SCRIPT_EVAL, 1);
        csp = csp.replacen("img-src 'self' blob:", IMG_DATA, 1);
    }
    let embeds = frame_src::loosen(&mut csp, res.extensions());
    let h = res.headers_mut();
    for (name, value) in FIXED {
        h.insert(name, HeaderValue::from_static(value));
    }
    if frame.is_some() {
        h.remove(header::X_FRAME_OPTIONS);
    }
    if let Some(v) = (frame.is_some() || eval || embeds)
        .then(|| HeaderValue::from_str(&csp).ok())
        .flatten()
    {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    res
}

#[cfg(test)]
#[path = "headers_tests.rs"]
mod tests;
