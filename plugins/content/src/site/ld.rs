//! DS-06 JSON-LD and the skin chrome from [`Settings`]. The identity node is a schema.org
//! `Person`, `MusicGroup`, `Organization` or `LocalBusiness` (`identity.kind`; DD-43: a
//! service-area business adds `areaServed` from `identity.area_served`), `@id` `<origin>/#identity`,
//! with `sameAs` from the confirmed socials; the `WebSite` node names it as publisher. An
//! organization (or group) also carries `logo` and `founder` (OH-29). No identity name =
//! no nodes, so an unconfigured site keeps its plain WebPage JSON-LD.

use lilith_skin::render::{safe_href, site_path, Chrome};
use serde_json::{json, Map, Value};

use super::Settings;

/// Name styling tokens the skin knows (`li-name-<token>`).
pub const STYLES: &[&str] = &["plain", "upper", "smallcaps"];
/// schema.org types `identity.kind` may name; anything else is a `Person`.
pub const KINDS: &[&str] = &["Person", "MusicGroup", "Organization", "LocalBusiness"];

/// The extra JSON-LD nodes for a site at `origin` (no trailing slash) named `site_name`.
pub fn jsonld(s: &Settings, origin: &str, site_name: &str) -> Vec<Value> {
    let Some(name) = s.get("identity.name") else {
        return Vec::new();
    };
    let kind = s
        .get("identity.kind")
        .filter(|k| KINDS.contains(&k.as_str()));
    let kind = kind.unwrap_or_else(|| "Person".into());
    let org = kind != "Person";
    let id = format!("{origin}/#identity");
    let mut node = Map::new();
    node.insert("@type".into(), kind.into());
    node.insert("@id".into(), id.clone().into());
    node.insert("name".into(), name.into());
    node.insert("url".into(), format!("{origin}/").into());
    let mut put = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            node.insert(k.into(), v.into());
        }
    };
    put("alternateName", s.get("identity.alternate_name"));
    put("slogan", s.get("identity.tagline"));
    let what = || s.get("identity.what_is");
    put("description", s.get("seo.description").or_else(what));
    put("image", s.get("seo.og_image").map(|i| absolute(origin, &i)));
    let contact = s.contact();
    let href = |p: &str| {
        contact
            .iter()
            .find_map(|(_, h)| h.strip_prefix(p).map(str::to_string))
    };
    put("email", href("mailto:"));
    put("telephone", href("tel:"));
    let logo = s.get("identity.logo_media").filter(|l| org && image_url(l));
    put("logo", logo.map(|l| absolute(origin, &l)));
    if let Some(f) = s.get("identity.owner_name").filter(|_| org) {
        node.insert("founder".into(), json!({"@type": "Person", "name": f}));
    }
    let same: Vec<Value> = s.socials().into_iter().map(|(_, u)| u.into()).collect();
    if !same.is_empty() {
        node.insert("sameAs".into(), same.into());
    }
    if let Some(area) = s.get("identity.area_served").filter(|_| org) {
        node.insert("areaServed".into(), area.into());
    }
    if let Some(city) = s.get("contact.location") {
        let addr = json!({"@type": "PostalAddress", "addressLocality": city});
        node.insert("address".into(), addr);
    }
    let site = json!({
        "@type": "WebSite",
        "@id": format!("{origin}/#website"),
        "name": site_name,
        "url": format!("{origin}/"),
        "publisher": {"@id": id},
    });
    vec![Value::Object(node), site]
}

/// A site path or an https URL with a plain host.
fn image_url(u: &str) -> bool {
    site_path(u) || (u.starts_with("https://") && safe_href(u).is_some())
}

fn absolute(origin: &str, p: &str) -> String {
    if p.starts_with("https://") {
        p.to_string()
    } else {
        format!("{origin}/{}", p.trim_start_matches('/'))
    }
}

/// The page chrome for every public page: name and styling, footer copy, socials,
/// contact and the JSON-LD nodes. All-empty settings give `Chrome::default()`.
pub fn chrome(s: &Settings, origin: &str, site_name: &str) -> Chrome {
    let style = s
        .get("identity.style")
        .filter(|t| STYLES.contains(&t.as_str()) && t != "plain");
    Chrome {
        name: s.get("identity.name").unwrap_or_default(),
        name_style: style.unwrap_or_default(),
        blurb: s.get("footer.blurb").unwrap_or_default(),
        legal: s.get("footer.legal").unwrap_or_default(),
        socials: s.socials(),
        contact: s.contact(),
        footer_links: Vec::new(), // lilithd fills it from nav.footer + the menu (OH-29)
        head_links: Vec::new(),   // lilithd fills it from brand.toml [head]
        ld: jsonld(s, origin, site_name),
        motion: s
            .get("motion.level")
            .filter(|m| ["full", "calm", "off"].contains(&m.as_str()))
            .unwrap_or_default(),
    }
}
