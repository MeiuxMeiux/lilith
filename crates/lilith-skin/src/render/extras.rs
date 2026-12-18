//! DS-06 page chrome from settings: a name override with a styling token, footer copy,
//! social links, contact lines and extra JSON-LD nodes. All data, all escaped here; an
//! empty field leaves no element and an all-default [`Chrome`] renders exactly as before.

mod page_ld; // DD-43 per-page Service/Offer + FAQPage
use super::url::{esc, safe_href, site_path};
use super::{Page, Site};
use serde_json::Value;

/// Settings-driven chrome for a page (shared by every page; part of the `nav` tag).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chrome {
    /// Header and footer name; empty = the site's.
    pub name: String,
    /// Name styling token (`[a-z-]`, e.g. `upper`): class `li-name-<token>` on the name.
    pub name_style: String,
    /// Footer blurb / legal line; empty = the site's (brand.toml).
    pub blurb: String,
    pub legal: String,
    /// Social links as (label, absolute https URL); others are dropped on render.
    pub socials: Vec<(String, String)>,
    /// Contact lines as (text, href): href `mailto:`/`https:`/`tel:+digits`, or empty.
    pub contact: Vec<(String, String)>,
    /// Footer page links as (label, site path), e.g. pages the header nav hides (OH-29);
    /// anything but a same-site path is dropped on render.
    pub footer_links: Vec<(String, String)>,
    /// Extra JSON-LD nodes (no `@context`); any = the page's JSON-LD becomes a `@graph`.
    pub ld: Vec<Value>,
    /// The owner's default motion level (`full`|`calm`|`off`); anything else = the skin's.
    pub motion: String,
    /// Product head links as (rel, same-site path): `icon`, `apple-touch-icon`, `manifest`.
    pub head_links: Vec<(String, String)>,
}

fn pick<'a>(over: &'a str, base: &'a str) -> &'a str {
    match over.trim() {
        "" => base,
        o => o,
    }
}

/// The header name and its class attribute (` li-name-x` or nothing).
pub(super) fn name<'a>(site: &'a Site, page: &'a Page) -> (&'a str, String) {
    let c = &page.chrome;
    let s = c.name_style.as_str();
    let ok =
        !s.is_empty() && s.len() <= 24 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    let class = if ok {
        format!(" li-name-{s}")
    } else {
        String::new()
    };
    (pick(&c.name, &site.name), class)
}

/// ` data-li-motion-default="<level>"` for `<html>` (DS-92), or nothing when unset/unknown.
pub(super) fn motion_attr(page: &Page) -> String {
    let m = page.chrome.motion.as_str();
    match m {
        "full" | "calm" | "off" => format!(" data-li-motion-default=\"{m}\""),
        _ => String::new(),
    }
}

/// Footer (brand, blurb, legal): the chrome's when set, else brand.toml's, else the name.
pub(super) fn copy<'a>(site: &'a Site, page: &'a Page) -> (&'a str, &'a str, &'a str) {
    let c = &page.chrome;
    let brand = pick(&c.name, pick(&site.brand, &site.name));
    (
        brand,
        pick(&c.blurb, &site.footer_blurb),
        pick(&c.legal, &site.footer_legal),
    )
}

fn https(u: &str) -> bool {
    u.starts_with("https://") && safe_href(u).is_some()
}

fn tel(u: &str) -> bool {
    u.strip_prefix("tel:+")
        .is_some_and(|d| !d.is_empty() && d.len() <= 20 && d.bytes().all(|b| b.is_ascii_digit()))
}

fn href_ok(u: &str) -> bool {
    https(u) || site_path(u) || tel(u) || (u.starts_with("mailto:") && safe_href(u).is_some())
}

/// The footer page links, the socials list and the contact block, in that order (each
/// omitted when empty).
pub(super) fn tail(page: &Page) -> String {
    let c = &page.chrome;
    let links: String = c
        .footer_links
        .iter()
        .filter(|(l, u)| !l.trim().is_empty() && site_path(u))
        .map(|(l, u)| format!("<li><a href=\"{}\">{}</a></li>", esc(u), esc(l.trim())))
        .collect();
    let mut out = String::new();
    if !links.is_empty() {
        out = format!("<ul class=\"li-site-links\" aria-label=\"More\">{links}</ul>");
    }
    let social: String = c
        .socials
        .iter()
        .filter(|(l, u)| !l.trim().is_empty() && https(u))
        .map(|(l, u)| {
            format!(
                "<li><a href=\"{}\" rel=\"me noopener\">{}</a></li>",
                esc(u),
                esc(l.trim())
            )
        })
        .collect();
    if !social.is_empty() {
        out.push_str(&format!(
            "<ul class=\"li-site-social\" aria-label=\"Social\">{social}</ul>"
        ));
    }
    let lines: String = c
        .contact
        .iter()
        .filter(|(t, _)| !t.trim().is_empty())
        .map(|(t, h)| match h.as_str() {
            h if href_ok(h) => format!("<a href=\"{}\">{}</a>", esc(h), esc(t.trim())),
            _ => format!("<span>{}</span>", esc(t.trim())),
        })
        .collect();
    if !lines.is_empty() {
        out.push_str(&format!(
            "<address class=\"li-site-contact\">{lines}</address>"
        ));
    }
    out
}

/// `base` alone when no extra nodes, else one `@graph`: base, settings nodes, page nodes.
pub(super) fn graph(mut base: Value, page: &Page) -> Value {
    let url = base.get("url").and_then(Value::as_str).unwrap_or_default();
    let own = page_ld::nodes(page, url);
    let extra = &page.chrome.ld;
    if extra.is_empty() && own.is_empty() {
        return base;
    }
    let ctx = base.as_object_mut().and_then(|o| o.remove("@context"));
    let mut nodes = vec![base];
    nodes.extend(extra.iter().cloned());
    nodes.extend(own);
    serde_json::json!({ "@context": ctx.unwrap_or(Value::Null), "@graph": nodes })
}
