//! BETA-E2E-01b: the admin page wears the visitor's skin via two same-origin, hashed,
//! immutable sheets /admin/assets/look-*.<hash>.css: kit (ui/kit tokens.css + base.css) and
//! the skin's colour tokens (pack + `auto` block, no site layout); `<html data-skin
//! data-theme>` is stamped. Pick: stored, cookie, `admin = true` product pack, admin default.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::http::header;
use axum::response::{IntoResponse, Response};
use lilith_skin::render::base_css;
use lilith_skin::Pack;
use lilith_store::{Store, Ulid};
use sha2::{Digest, Sha256};

use crate::skin::choice::{latest, Choice};
use crate::skin::settings::{current, Base, OnOff};
use crate::skin::{css, Mode, DEFAULT_ID, DIY_ID};

const KIT: [&str; 2] = [
    include_str!("../../../ui/kit/tokens/tokens.css"),
    include_str!("../../../ui/kit/tokens/base.css"),
];

const CSS: &str = "text/css; charset=utf-8";
const FOREVER: &str = "public, max-age=31536000, immutable";

/// (hashed file name, bytes).
type Sheet = (String, Arc<[u8]>);

/// `<stem>.<sha256/16>.css`; the hash in the URL is what makes `immutable` safe.
fn sheet(stem: &str, css: String) -> Sheet {
    let hash: String = Sha256::digest(css.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (format!("{stem}.{hash}.css"), css.into_bytes().into())
}

/// The sheet minus the public site's layout (the admin shell lays itself out).
fn tokens_only(full: &str) -> String {
    full.strip_suffix(base_css()).unwrap_or(full).to_string()
}

/// The admin page's skin sheets and how a request picks one.
#[derive(Debug)]
pub struct Looks {
    store: Store,
    kit: Sheet,
    packs: BTreeMap<String, Sheet>,
    base: Pack,
    diy: Mutex<Option<(Vec<String>, Sheet)>>,
}

/// What one admin page wears: `<html>` attributes and the `<link>` tags.
#[derive(Debug, Clone, PartialEq)]
pub struct Worn {
    pub skin: String,
    pub mode: Mode,
    pub links: String,
}

impl Looks {
    /// Every embedded pack's sheet, built once at boot.
    pub fn new(store: Store) -> Result<Self, String> {
        let fonts = crate::skin::fonts()?;
        let mut packs = BTreeMap::new();
        for id in crate::skin::ids() {
            let full = css::pack_css(&crate::skin::by_id(id, &fonts)?);
            packs.insert(
                id.to_string(),
                sheet(&format!("look-skin-{id}"), tokens_only(&full)),
            );
        }
        let kit = sheet("look-kit", KIT.join("\n"));
        let (base, diy) = (crate::skin::pack(&fonts)?, Mutex::new(None));
        Ok(Self {
            store,
            kit,
            packs,
            base,
            diy,
        })
    }

    /// The DIY sheet for `seeds` (derived once per seed set); `None` if they don't solve.
    fn diy(&self, seeds: &[String]) -> Option<Sheet> {
        let mut g = self.diy.lock().ok()?;
        if let Some((_, sh)) = g.as_ref().filter(|(s, _)| s == seeds) {
            return Some(sh.clone()); // same seeds, same sheet
        }
        let full = css::diy_css(&self.base, seeds).ok()?;
        let sh = sheet("look-diy", tokens_only(&full));
        *g = Some((seeds.to_vec(), sh.clone()));
        Some(sh)
    }

    /// The look for `user` (signed in) with the raw `Cookie` header. Read-only.
    pub fn wear(&self, user: Option<Ulid>, cookie: Option<&str>) -> Worn {
        let settings = self.store.read(current).map(|s| s.0).unwrap_or_default();
        let mut choice = Choice::default();
        if settings.user_choice == OnOff::On {
            let stored = user.and_then(|u| {
                let u = u.to_string();
                self.store.read(|c| latest(c, &u)).ok().flatten()
            });
            choice = stored
                .or_else(|| cookie.and_then(Choice::from_header))
                .unwrap_or_default();
        }
        let base = match (crate::skin::product::admin(), &settings.default) {
            (Some(id), _) => id.to_string(),
            (None, Base::Pack(id)) => id.clone(),
            (None, Base::Seeds(_)) => DIY_ID.to_string(),
        };
        let mode = choice.mode.unwrap_or(settings.mode_default);
        let mut skin = choice.skin.unwrap_or(base);
        let picked = match (&settings.default, skin.as_str()) {
            (Base::Seeds(seeds), DIY_ID) => self.diy(seeds),
            (_, id) => self.packs.get(id).cloned(),
        };
        let sh = picked.unwrap_or_else(|| {
            skin = DEFAULT_ID.to_string();
            self.packs[DEFAULT_ID].clone()
        });
        let links = [&self.kit.0, &sh.0]
            .map(|n| format!("<link rel=\"stylesheet\" href=\"/admin/assets/{n}\">"))
            .concat();
        Worn { skin, mode, links }
    }

    fn file(&self, name: &str) -> Option<Arc<[u8]>> {
        let diy = self.diy.lock().ok().and_then(|g| g.clone()).map(|d| d.1);
        std::iter::once(&self.kit)
            .chain(self.packs.values())
            .chain(diy.as_ref())
            .find(|s| s.0 == name)
            .map(|s| s.1.clone())
    }

    /// A known hashed sheet for `GET /admin/assets/{file}` (the shell's own route falls
    /// back here), else `None`.
    pub fn serve(&self, name: &str) -> Option<Response> {
        let h = [
            (header::CONTENT_TYPE, CSS),
            (header::CACHE_CONTROL, FOREVER),
        ];
        self.file(name).map(|b| (h, b.to_vec()).into_response())
    }
}
