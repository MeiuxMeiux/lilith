//! W3-07b: every page wears the visitor's resolved skin + mode from the first byte. The
//! cached page is rendered once with the default sheet; per request the server stamps
//! `<html data-skin data-theme>` and points the link at the chosen sheet. Pack sheets are
//! in-memory `/assets/skin-<id>.<hash>.css`; a DIY default is derived on demand and served
//! at `/skin/diy.<hash>.css` (it can change at runtime; the hash keeps it cacheable).

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_kernel::http::{FrameAncestors, MemAssets};
use lilith_skin::FontCatalog;

use super::Site;
use crate::settings::skin::Base;
use crate::skin::stamp::{preview, resolve, stamp, Look};
use crate::skin::{css, DIY_ID};

/// The DIY sheet cache: (seeds, file name, bytes).
pub(super) type Diy = Option<(Vec<String>, String, Arc<[u8]>)>;

/// Every embedded pack's sheet: (pack id -> file name, file name -> bytes).
pub(super) fn sheets(fonts: &FontCatalog) -> Result<(HashMap<String, String>, MemAssets), String> {
    let (mut sheets, mut assets) = (HashMap::new(), MemAssets::new());
    for id in crate::skin::ids() {
        let sheet = css::pack_css(&crate::skin::by_id(id, fonts)?);
        let name = css::hashed(id, &sheet);
        assets.insert(name.clone(), sheet.into_bytes().into());
        sheets.insert(id.to_string(), name);
    }
    super::islands::add_loader(&mut assets); // W4-08c: the hashed islands loader
                                             // The member portal sheet, linked only on pages that mount a portal island.
    let portal = lilith_skin::render::portal_href().trim_start_matches("/assets/");
    let css = lilith_skin::render::portal_css();
    assets.insert(portal.to_string(), css.as_bytes().to_vec().into());
    Ok((sheets, assets))
}

impl Site {
    /// Every pack's stylesheet as in-memory assets: hashed file name -> bytes.
    pub fn assets(&self) -> lilith_kernel::http::MemAssets {
        self.assets.clone()
    }

    pub(crate) fn look(&self, req: &Request) -> Look {
        let cookie = req
            .headers()
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok());
        let mut look = resolve(&self.store, &self.sessions, cookie);
        preview(&mut look, req.uri().query()); // DS-24 gallery thumbnails
        look
    }

    /// The DIY sheet for `seeds` (derived once per seed set).
    fn diy(&self, seeds: &[String]) -> Option<(String, Arc<[u8]>)> {
        let mut g = self.diy.lock().ok()?;
        if let Some((s, name, bytes)) = g.as_ref() {
            if s == seeds {
                return Some((name.clone(), bytes.clone()));
            }
        }
        let sheet = css::diy_css(&self.base, seeds).ok()?;
        let name = css::hashed(DIY_ID, &sheet);
        let bytes: Arc<[u8]> = sheet.into_bytes().into();
        *g = Some((seeds.to_vec(), name.clone(), bytes.clone()));
        Some((name, bytes))
    }

    /// The stylesheet href for `look`; anything unknown falls back to the default sheet.
    fn href(&self, look: &Look) -> String {
        if look.skin == DIY_ID {
            if let Base::Seeds(seeds) = &look.settings.default {
                if let Some((name, _)) = self.diy(seeds) {
                    return format!("/skin/{name}");
                }
            }
        }
        match self.sheets.get(&look.skin) {
            Some(name) => format!("/assets/{name}"),
            None => self.renderer.site.css_href.clone(),
        }
    }

    /// The page as `look` wears it (plus a rotated session cookie, if any).
    pub(super) fn wear(&self, code: StatusCode, page: &str, look: &Look) -> Response {
        // minijinja escapes `/` as `&#x2f;` inside attributes.
        let from = self.renderer.site.css_href.replace('/', "&#x2f;");
        let mut res = html(code, &stamp(page, look, &from, &self.href(look)));
        let set = look.set_cookie.as_deref().map(HeaderValue::from_str);
        if let Some(Ok(v)) = set {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
        if let Some(f) = FrameAncestors::new(&["'self'"]).filter(|_| look.preview) {
            res.extensions_mut().insert(f);
        }
        res
    }
}

/// `GET /skin/diy.<hash>.css`: the live DIY default's sheet; any other name is 404.
pub(super) async fn diy_css(State(site): State<Arc<Site>>, Path(file): Path<String>) -> Response {
    let settings = site.store.read(crate::settings::skin::current);
    let Ok((
        crate::settings::skin::SkinSettings {
            default: Base::Seeds(seeds),
            ..
        },
        _,
    )) = settings
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match site.diy(&seeds) {
        Some((name, bytes)) if name == file => (
            [
                (header::CONTENT_TYPE, "text/css; charset=utf-8"),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            bytes.to_vec(),
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

fn html(code: StatusCode, body: &str) -> Response {
    let mut res = (code, body.to_string()).into_response();
    let ct = HeaderValue::from_static("text/html; charset=utf-8");
    res.headers_mut().insert(header::CONTENT_TYPE, ct);
    res
}
