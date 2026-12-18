//! BETA-PL-05: `[routes]` in `plugin.toml`. Plugin routes are deny by default: the kernel
//! gate wants a session for every route not listed in `public`, and the CSRF header on
//! every non-GET one. Entries are `"METHOD /path"` under `/p/<id>` (`{name}` = one
//! segment; `GET` also covers `HEAD`). A public non-GET entry must also be listed in
//! exactly one of `anansi` (a host Anansi row guards it) or `signed` (provider signature
//! or secret path, checked by the plugin's Host); the kernel refuses to load a plugin
//! with a public non-GET route that has neither (BETA-PL-06). A public template must not shadow a
//! private static route of the same plugin (`GET /c/{x}` vs a private `GET /c/mine`).

use serde::Deserialize;

/// Most entries each `[routes]` list may hold.
pub const MAX_ROUTES: usize = 64;
const METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE"];

/// `[routes]`: anonymous entries and how each public non-GET one is guarded.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Routes {
    /// Routes anyone may call without a session (`"GET /catalog"`).
    #[serde(default)]
    pub public: Vec<String>,
    /// Public non-GET routes a host Anansi row guards (bot check, rate, size).
    #[serde(default)]
    pub anansi: Vec<String>,
    /// Public non-GET routes the Host verifies by provider signature or secret path.
    #[serde(default)]
    pub signed: Vec<String>,
    /// Legacy third list, kept so old manifests parse: the kernel refuses to load a plugin
    /// with any entry here (BETA-PL-06); give the route an Anansi row instead.
    #[serde(default)]
    pub unguarded: Vec<String>,
}

impl Routes {
    /// True when `method path` (path relative to `/p/<id>`) matches a `public` entry.
    pub fn is_public(&self, method: &str, path: &str) -> bool {
        let method = if method == "HEAD" { "GET" } else { method };
        let path = if path.is_empty() { "/" } else { path };
        self.public.iter().any(|e| match split(e) {
            Some((m, p)) => m == method && matches(p, path),
            None => false,
        })
    }

    /// Shape, uniqueness and guard rules; the error names the field and entry.
    pub(crate) fn check(&self) -> Result<(), String> {
        for (field, xs) in [
            ("public", &self.public),
            ("anansi", &self.anansi),
            ("signed", &self.signed),
            ("unguarded", &self.unguarded),
        ] {
            if xs.len() > MAX_ROUTES {
                return Err(format!(
                    "routes.{field}: {} entries, at most {MAX_ROUTES}",
                    xs.len()
                ));
            }
            for (i, x) in xs.iter().enumerate() {
                if split(x).is_none() {
                    return Err(format!(
                        "routes.{field}[{i}] {x:?} must be \"METHOD /path\" ({})",
                        METHODS.join("|")
                    ));
                }
                if xs[..i].contains(x) {
                    return Err(format!("routes.{field}[{i}] {x:?} is listed twice"));
                }
            }
        }
        for x in self
            .anansi
            .iter()
            .chain(&self.signed)
            .chain(&self.unguarded)
        {
            if !self.public.contains(x) || x.starts_with("GET ") {
                return Err(format!(
                    "routes: {x:?} guarded but not a public non-GET entry"
                ));
            }
        }
        for x in self.public.iter().filter(|x| !x.starts_with("GET ")) {
            let n = [&self.anansi, &self.signed, &self.unguarded]
                .iter()
                .filter(|l| l.contains(x))
                .count();
            if n != 1 {
                return Err(format!(
                    "routes: public non-GET {x:?} must be in exactly one of anansi, signed, \
                     unguarded ({n})"
                ));
            }
        }
        Ok(())
    }
}

/// `"METHOD /path"` -> (method, path) when both parts are well formed.
fn split(entry: &str) -> Option<(&str, &str)> {
    let (m, p) = entry.split_once(' ')?;
    (METHODS.contains(&m) && entry.len() <= 200 && valid_path(p)).then_some((m, p))
}

/// `/` or `/seg/...`: each segment `[a-z0-9._-]+` (not `.`/`..`) or `{name}`.
fn valid_path(p: &str) -> bool {
    if p == "/" {
        return true;
    }
    let Some(rest) = p.strip_prefix('/') else {
        return false;
    };
    rest.split('/').all(|s| {
        let lit = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c))
        };
        match s.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            Some(name) => lit(name) && !name.contains('.'),
            None => lit(s) && s != "." && s != "..",
        }
    })
}

/// Segment-wise match; `{name}` matches one non-empty segment.
fn matches(pattern: &str, path: &str) -> bool {
    let (mut a, mut b) = (pattern.split('/'), path.split('/'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(p), Some(s)) if p.starts_with('{') => {
                if s.is_empty() {
                    return false;
                }
            }
            (Some(p), Some(s)) if p == s => {}
            _ => return false,
        }
    }
}
