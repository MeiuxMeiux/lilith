//! Per-response third-party loosenings for click-to-load embeds, applied by
//! `headers::apply` (sources checked by the same rule as frame-ancestors):
//! [`FrameSrc`] (player frames) and [`ScriptSrc`] (a player's widget API script).
//! [`SiteSrc`] is the one site-wide loosening (a host's analytics beacon), set from config.

use axum::http::{header, Extensions, HeaderValue};
use axum::{response::Response, Router};

use super::source_ok;

/// A page with click-to-load embeds puts this in its response extensions: the CSP gains
/// `frame-src 'self' <origins>`. Origins are `https://host[:port]` only (else `None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSrc(String);

/// A page that drives a player through its widget API (a mini player bar) puts this in
/// its response extensions: `script-src` gains exactly these `https://host[:port]`
/// origins on that response only. No inline script, no eval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptSrc(String);

fn join<S: AsRef<str>>(origins: &[S]) -> Option<String> {
    let ok = |s: &str| s != "'self'" && source_ok(s);
    let all = !origins.is_empty() && origins.iter().all(|s| ok(s.as_ref()));
    let list = || origins.iter().map(|s| s.as_ref()).collect::<Vec<_>>();
    all.then(|| list().join(" "))
}

impl FrameSrc {
    pub fn new<S: AsRef<str>>(origins: &[S]) -> Option<Self> {
        join(origins).map(Self)
    }

    /// The space-joined origins.
    pub fn origins(&self) -> &str {
        &self.0
    }
}

impl ScriptSrc {
    pub fn new<S: AsRef<str>>(origins: &[S]) -> Option<Self> {
        join(origins).map(Self)
    }

    /// The space-joined origins.
    pub fn origins(&self) -> &str {
        &self.0
    }
}

/// Apply the embed loosenings in `ext` to `csp`; `true` when any applied.
pub(super) fn loosen(csp: &mut String, ext: &Extensions) -> bool {
    let f = ext.get::<FrameSrc>().map(|f| f.origins().to_string());
    let s = ext.get::<ScriptSrc>().map(|s| s.origins().to_string());
    if let Some(f) = &f {
        let to = format!("frame-src 'self' {f}; frame-ancestors");
        *csp = csp.replacen("frame-ancestors", &to, 1);
    }
    if let Some(s) = &s {
        // After ScriptEval (if any): "script-src 'self'" stays the directive's prefix.
        *csp = csp.replacen("script-src 'self'", &format!("script-src 'self' {s}"), 1);
    }
    f.is_some() || s.is_some()
}

/// Site-wide third-party origins a host allows on every response (e.g. an edge
/// analytics beacon and its report endpoint): `script-src` and `connect-src` gain exactly
/// these `https://host[:port]` origins. [`SiteSrc::layer`] applies it outside the shell
/// layers, so it covers every page, error and teaser. Empty lists change nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SiteSrc {
    script: String,
    connect: String,
}

impl SiteSrc {
    /// `None` when any origin is not `https://host[:port]`.
    pub fn new<S: AsRef<str>>(script: &[S], connect: &[S]) -> Option<Self> {
        let part = |o: &[S]| {
            if o.is_empty() {
                Some(String::new())
            } else {
                join(o)
            }
        };
        Some(Self {
            script: part(script)?,
            connect: part(connect)?,
        })
    }

    /// Add the origins to the CSP already on `res` (no CSP header = untouched).
    pub fn apply(&self, res: &mut Response) {
        let h = res.headers_mut();
        let Some(mut csp) = h
            .get(header::CONTENT_SECURITY_POLICY)
            .and_then(|v| v.to_str().ok())
            .map(String::from)
        else {
            return;
        };
        for (dir, add) in [
            ("script-src 'self'", &self.script),
            ("connect-src 'self'", &self.connect),
        ] {
            if !add.is_empty() {
                csp = csp.replacen(dir, &format!("{dir} {add}"), 1);
            }
        }
        if let Ok(v) = HeaderValue::from_str(&csp) {
            h.insert(header::CONTENT_SECURITY_POLICY, v);
        }
    }

    /// Wrap a finished app (after `with_layers`): every response gets [`SiteSrc::apply`].
    pub fn layer(self, app: Router) -> Router {
        app.layer(axum::middleware::map_response(move |mut res: Response| {
            let s = self.clone();
            async move {
                s.apply(&mut res);
                res
            }
        }))
    }
}

#[cfg(test)]
#[path = "frame_src_tests.rs"]
mod tests;
