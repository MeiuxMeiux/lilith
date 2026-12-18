//! The `/admin` page gate (W3-05a): a valid session whose user has no admin space gets
//! a 403 page (stylesheets only, no script, same CSP as every response) instead of the
//! shell. Signed-out visitors and the public modes always get the shell page.
//! BETA-E2E-01b: both pages wear the visitor's skin ([`Looks`], admin_look.rs).

use std::sync::Arc;

use axum::extract::Path as UrlPath;
use axum::http::{header, HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Extension, Router};
use lilith_auth::session::Session;

use super::{doc, serve, Assets, PAGES};

#[path = "admin_look.rs"]
mod look;
pub use look::{Looks, Worn};
#[path = "admin_icons.rs"]
mod icons;
use icons::{brand_links, icons};

/// Stamp `<html data-skin data-theme>`, the brand icons and the look's sheets onto a page from [`doc`].
fn dress(page: String, w: Option<&Worn>) -> String {
    let page = icons(page, &brand_links());
    let Some(w) = w else { return page };
    let attrs = format!(
        " data-skin=\"{}\" data-theme=\"{}\"",
        w.skin,
        w.mode.as_str()
    );
    page.replacen("<html", &format!("<html{attrs}"), 1)
        .replacen("</head>", &format!("{}</head>", w.links), 1)
}

/// Does a signed-in user get the shell? (W3-05a: false = no space, 403 page.)
pub type Gate = Arc<dyn Fn(lilith_store::Ulid) -> bool + Send + Sync>;

impl Assets {
    /// The no-space page (W3-05a): stylesheets only, no script, nothing to mount.
    pub fn denied(&self, product: &str) -> String {
        let body = "<main class=\"li-denied\"><h1>No admin access</h1><p>Your account has no \
                    admin area. Ask an owner to give you a role.</p></main>";
        doc(product, &self.links(false), body)
    }
}

/// As [`routes`], but a valid session on `/admin` that `gate` refuses gets the 403
/// page. Signed-out visitors and the public modes (setup, link, add-device, recover)
/// always get the shell page; the gate is never asked for them. `looks` (None = unstyled,
/// e.g. tests) dresses both pages in the visitor's skin.
pub fn routes_gated(assets: Assets, product: String, gate: Gate, looks: Option<Looks>) -> Router {
    let a = Arc::new(assets);
    let looks = looks.map(Arc::new);
    let l2 = looks.clone();
    let (a2, a3, p) = (a.clone(), a.clone(), Arc::new(product));
    let html = || {
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ]
    };
    let page = move |gated: bool| {
        let (a, p, gate, looks) = (a.clone(), p.clone(), gate.clone(), looks.clone());
        move |s: Option<Extension<Session>>, h: HeaderMap| {
            let (a, p, gate, looks) = (a.clone(), p.clone(), gate.clone(), looks.clone());
            async move {
                let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
                let user = s.as_ref().map(|Extension(s)| s.user);
                let worn = looks.map(|l| l.wear(user, cookie));
                if let Some(Extension(s)) = s.as_ref().filter(|_| gated) {
                    if !gate(s.user) {
                        let page = dress(a.denied(&p), worn.as_ref());
                        return (StatusCode::FORBIDDEN, html(), page);
                    }
                }
                let csrf = s.map(|Extension(s)| s.csrf());
                let page = dress(a.page(&p, csrf.as_deref()), worn.as_ref());
                (StatusCode::OK, html(), page)
            }
        }
    };
    PAGES
        .iter()
        .fold(Router::new(), |r, path| {
            r.route(path, get(page(matches!(*path, "/admin" | "/admin/"))))
        })
        .route(
            "/admin/assets/{file}",
            get(move |UrlPath(f): UrlPath<String>| {
                let (a, l) = (a2.clone(), l2.clone());
                async move {
                    let look = l.as_ref().filter(|_| f.starts_with("look-"));
                    look.and_then(|l| l.serve(&f))
                        .unwrap_or_else(|| serve(&a, &f))
                }
            }),
        )
        .route(
            "/admin/assets/chunks/{file}",
            get(move |UrlPath(f): UrlPath<String>| {
                let a = a3.clone();
                async move { serve(&a, &format!("chunks/{f}")) }
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::Mode;

    #[test]
    fn a_cookie_choice_is_worn_and_junk_falls_back_to_the_default_skin() {
        let dir = tempfile::tempdir().unwrap();
        let store = lilith_store::Store::open(dir.path().join("nocturne.sqlite")).unwrap();
        let looks = Looks::new(store).unwrap();
        let w = looks.wear(None, Some("a=b; li_skin=paper.light"));
        assert_eq!((w.skin.as_str(), w.mode), ("paper", Mode::Light));
        assert!(
            w.links.contains("/admin/assets/look-kit.")
                && w.links.contains("/admin/assets/look-skin-paper.")
        );
        for junk in ["li_skin=nope.dark", "li_skin=%3Cx.light"] {
            assert_eq!(looks.wear(None, Some(junk)).skin, crate::skin::DEFAULT_ID);
        }
        let page = dress(doc("Nocturne", "", ""), Some(&w));
        assert!(page.contains("<html data-skin=\"paper\" data-theme=\"light\" lang=\"en\">"));
        assert!(
            page.contains(".css\"></head>")
                && page.contains("<link rel=\"stylesheet\" href=\"/admin/assets/look-kit.")
        );
        assert!(!page.contains("style=") && !page.contains("<script"));
    }

    #[test]
    fn the_shell_wears_the_brand_icon_so_chromium_never_asks_favicon_ico() {
        let page = icons(doc("N", "", ""), &[("icon".into(), "/b/f.svg".into())]);
        let want = "<link rel=\"icon\" href=\"/b/f.svg\" type=\"image/svg+xml\"></head>";
        assert!(page.contains(want));
        assert_eq!(icons(doc("N", "", ""), &[]), doc("N", "", ""));
    }
}
