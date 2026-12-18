//! W6-07c seasons on the site: stored as `seasons` in the `site` settings object (new
//! revision per save, no table). Per request the season active today (UTC) is re-checked
//! for AA against the active skin; a failing one is skipped (logged once, never edited).
//! Its sheet is served from memory at `/assets/season/<hash>.css` (one path segment more
//! than the kernel's `/assets/{file}`, so it reaches this router; same origin, CSP as-is).

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_skin::season::{active, check_aa, season_css, skin_variants, Tokens};
use lilith_skin::{MonthDay, Season, SeasonLink};
use lilith_store::Conn;
use sha2::{Digest, Sha256};

use super::security::site_settings;
use super::Site;
use crate::settings::skin::{Base, SkinSettings};

mod api;
mod clock;
pub(super) use api::routes;
pub use clock::{fix_today, month_day, today};

/// Key under the `site` settings object.
pub const KEY: &str = "seasons";
/// URL prefix of the season sheet (`SeasonLink` requires `/assets/season…`).
pub const PREFIX: &str = "/assets/season/";

/// The active sheet: (link, file name, bytes).
type On = (SeasonLink, String, Arc<[u8]>);

/// Last (stored json, skin rev, day) seen, its sheet, and (season, skin rev) already logged.
#[derive(Default)]
pub(super) struct Cache {
    key: Option<(String, i64, MonthDay)>,
    on: Option<On>,
    logged: HashSet<(String, i64)>,
}

/// The stored seasons (empty before the first save or on a bad row).
pub fn stored(c: &Conn<'_>) -> lilith_store::Result<Vec<Season>> {
    let v = site_settings(c)?.get(KEY).cloned();
    Ok(v.and_then(|j| serde_json::from_value(j).ok())
        .unwrap_or_default())
}

/// The active skin's (dark, light) tokens: the admin default pack, or a DIY seed set
/// laid over the default pack.
pub fn skin_tokens(s: &SkinSettings) -> Result<(Tokens, Tokens), String> {
    let fonts = crate::skin::fonts()?;
    match &s.default {
        Base::Pack(id) => Ok(skin_variants(&crate::skin::by_id(id, &fonts)?.css)),
        Base::Seeds(seeds) => {
            let (mut d, mut l) = skin_variants(&crate::skin::pack(&fonts)?.css);
            let (dd, ll) = crate::skin::css::derive_both(seeds).map_err(|e| e.to_string())?;
            d.extend(dd.tokens.into_iter().map(|(k, v)| (k.to_string(), v)));
            l.extend(ll.tokens.into_iter().map(|(k, v)| (k.to_string(), v)));
            Ok((d, l))
        }
    }
}

fn sheet(
    seasons: &[Season],
    skin: &SkinSettings,
    rev: i64,
    day: MonthDay,
    c: &mut Cache,
) -> Option<On> {
    let s = active(seasons, day)?;
    let checked =
        skin_tokens(skin).and_then(|(d, l)| check_aa(s, &d, &l).map_err(|e| e.to_string()));
    if let Err(e) = checked {
        if c.logged.insert((s.id.clone(), rev)) {
            tracing::warn!(season = %s.id, "season skipped on the active skin: {e}");
        }
        return None;
    }
    let body = season_css(s);
    let hash: String = Sha256::digest(body.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let file = format!("{hash}.css");
    let link = SeasonLink::new(&s.id, &format!("{PREFIX}{file}"))?;
    Some((link, file, body.into_bytes().into()))
}

impl Site {
    /// The link for today's season, if one is active and passes AA on the active skin.
    /// Any change (seasons saved, skin switched, a new day) evicts every cached page.
    pub(super) fn season(&self) -> Option<SeasonLink> {
        self.season_on().map(|o| o.0)
    }

    fn season_on(&self) -> Option<On> {
        let day = today();
        let read = self.store.read(|c| {
            let raw = site_settings(c)?.get(KEY).map(ToString::to_string);
            Ok((
                raw.unwrap_or_default(),
                stored(c)?,
                crate::settings::skin::current(c)?,
            ))
        });
        let (raw, seasons, (skin, rev)) = read.ok()?;
        let mut g = self.season.lock().ok()?;
        let key = (raw, rev, day);
        if g.key.as_ref() != Some(&key) {
            let on = sheet(&seasons, &skin, rev, day, &mut g);
            if g.key.is_some() || on.is_some() {
                self.renderer.publish(&[super::serve::NAV_TAG]);
            }
            (g.key, g.on) = (Some(key), on);
        }
        g.on.clone()
    }
}

/// `GET /assets/season/<hash>.css`: today's season sheet; any other name is 404.
pub(super) async fn asset(State(site): State<Arc<Site>>, Path(file): Path<String>) -> Response {
    match site.season_on() {
        Some((_, name, bytes)) if name == file => (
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
