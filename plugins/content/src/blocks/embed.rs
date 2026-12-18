//! Lowering an `embed` block (DS-05). In order: an enabled provider's share URL becomes
//! a click-to-load facade (`{provider, media}` only, no third-party URL in the page); a
//! legacy allowlisted host with a typed id becomes the skin's frame; anything else is a
//! plain link (the skin refuses a dangerous scheme even there).

use super::embed_providers::{by_host, media};
use super::lower::{embed, embed_host, Embed};
use super::{RenderCfg, SkinBlock as S};
use lilith_skin::render::Facade as SkinFacade;

/// The enabled provider and media ref for `url`, if any.
pub fn facade(url: &str, cfg: &RenderCfg) -> Option<(&'static str, String)> {
    let host = embed_host(url)?;
    let p = by_host(&host).filter(|p| cfg.embed_providers.iter().any(|e| e == p.id))?;
    let u = url.trim();
    let after = &u[8..];
    let path = after.find(['/', '?']).map_or("", |i| &after[i..]);
    Some((p.id, media(p, &host, path)?))
}

/// Lower one embed block.
pub(super) fn lower(url: String, title: String, cfg: &RenderCfg) -> S {
    if let Some((provider, media)) = facade(&url, cfg) {
        return S::Facade(SkinFacade {
            provider: provider.into(),
            media,
            title,
        });
    }
    match (embed(&url, cfg), embed_id(&url)) {
        // A provider share URL that does not parse is a link, never a legacy frame.
        (Embed::Allowed(host), Some(id)) if by_host(&host).is_none() => {
            S::Embed { host, id, title }
        }
        _ => S::Cta {
            label: if title.is_empty() { url.clone() } else { title },
            href: url,
        },
    }
}

/// The typed id of an allowlisted embed: the last path segment, `[A-Za-z0-9_-]{1,64}`.
pub fn embed_id(url: &str) -> Option<String> {
    let rest = url.trim().get(8..)?;
    let path = &rest[rest.find('/')?..];
    let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
    let id = path.trim_end_matches('/').rsplit('/').next()?;
    let ok = (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then(|| id.to_string())
}
