//! Which skin and mode a request wears, decided on the server so the first byte is right:
//! user_choice on -> the signed-in user's stored choice, else the `li_skin` cookie, else
//! the admin defaults; user_choice off -> the admin defaults, cookie ignored. A signed-in
//! user with no stored choice but a cookie gets the cookie merged into the account.
//! DS-24: a `?skin=<pack>[&mode=]` query beats all of that for one response ([`preview`]).

use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_store::Store;

use super::choice::{insert, latest, Choice};
use super::settings::{current, Base, OnOff, SkinSettings};
use super::{Mode, DIY_ID};

#[path = "skin_body.rs"]
mod body;

/// The resolved look: skin id (a pack id, or `diy`), mode, and the live settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub skin: String,
    pub mode: Mode,
    pub settings: SkinSettings,
    /// A rotated session cookie (privilege change) the response must carry.
    pub set_cookie: Option<String>,
    /// DS-24: a `?skin=` preview (a gallery thumbnail): never stored, frameable by 'self'.
    pub preview: bool,
}

/// Resolve the look for a request carrying `cookie` (the raw `Cookie` header).
pub fn resolve(store: &Store, sessions: &Sessions, cookie: Option<&str>) -> Look {
    let settings = store.read(current).map(|s| s.0).unwrap_or_default();
    let base = match &settings.default {
        Base::Pack(id) => id.clone(),
        Base::Seeds(_) => DIY_ID.to_string(),
    };
    let mut choice = Choice::default();
    let mut set_cookie = None;
    if settings.user_choice == OnOff::On {
        let jar = cookie.and_then(Choice::from_header);
        let user = cookie
            .and_then(from_cookie_header)
            .and_then(|t| sessions.resolve(store, t).ok())
            .map(|s| {
                set_cookie = s.rotated.map(|i| i.cookie);
                s.user.to_string()
            });
        let stored = match &user {
            Some(u) => store.read(|c| latest(c, u)).ok().flatten(),
            None => None,
        };
        if let (Some(u), None, Some(j)) = (&user, &stored, &jar) {
            let _ = store.write(|c| insert(c, u, j));
        }
        choice = stored.or(jar).unwrap_or_default();
    }
    Look {
        skin: choice.skin.unwrap_or(base),
        mode: choice.mode.unwrap_or(settings.mode_default),
        settings,
        set_cookie,
        preview: false,
    }
}

/// Query > cookie > default: a known pack in `?skin=` (and `mode=`) wears that look for
/// this response only; nothing is stored. Unknown ids are ignored.
pub fn preview(look: &mut Look, query: Option<&str>) {
    let q = |k: &str| {
        query?
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v)
    };
    let Some(id) = q("skin").filter(|id| super::known(id)) else {
        return;
    };
    look.skin = id.to_string();
    look.mode = q("mode").and_then(Mode::parse).unwrap_or(look.mode);
    look.preview = true;
}

/// Stamp `data-skin` + `data-theme` on the first `<html` tag, the worn skin's layout on the
/// first `<body>` (OH-31: the cached page carries the configured skin's), and point the
/// stylesheet link (`href="<from>"`) at `to`. Skin ids are `[a-z0-9-]` (packs or `diy`).
pub fn stamp(html: &str, look: &Look, from: &str, to: &str) -> String {
    let attrs = format!(
        " data-skin=\"{}\" data-theme=\"{}\"",
        look.skin,
        look.mode.as_str()
    );
    let mut out = match html.find("<html") {
        Some(i) => format!("{}{attrs}{}", &html[..i + 5], &html[i + 5..]),
        None => html.to_string(),
    };
    let base = match &look.settings.default {
        Base::Pack(id) => id.as_str(),
        Base::Seeds(_) => DIY_ID,
    };
    if look.skin != base {
        out = body::wear(out, &look.skin); // the default look keeps the product's layout
    }
    if from != to {
        out = out.replacen(&format!("href=\"{from}\""), &format!("href=\"{to}\""), 1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(skin: &str, mode: Mode) -> Look {
        let settings = SkinSettings::default();
        let skin = skin.into();
        Look {
            skin,
            mode,
            settings,
            set_cookie: None,
            preview: false,
        }
    }

    #[test]
    fn stamps_the_html_tag_and_swaps_the_sheet() {
        let page =
            "<html lang=\"en\"><head><link href=\"/a.css\"></head><body data-li-header=\"x\"><p>";
        let out = stamp(page, &look("paper", Mode::Light), "/a.css", "/b.css");
        assert!(out.contains("<html data-skin=\"paper\" data-theme=\"light\" lang=\"en\">"));
        assert!(out.contains("href=\"/b.css\"") && !out.contains("/a.css"));
        assert!(
            out.ends_with("<body><p>"),
            "a plain pack drops the layout: {out}"
        );
    }

    #[test]
    fn a_known_skin_query_wins_for_one_response() {
        let mut look = look("vesper", Mode::Dark);
        preview(&mut look, Some("x=1&skin=nope"));
        assert!(!look.preview && look.skin == "vesper");
        preview(&mut look, Some("skin=paper&mode=light"));
        assert!(look.preview && look.skin == "paper" && look.mode == Mode::Light);
    }
}
