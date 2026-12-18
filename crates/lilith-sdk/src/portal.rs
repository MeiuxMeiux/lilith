//! `[[portal]]` entries (REL-18): what a plugin offers a signed-in member on the portal home
//! (`/account`). The host lists an entry only while its plugin is enabled and, when `perm` is
//! set, only to a user holding it, checked live (the same registry model as `[[nav]]`).

use serde::Deserialize;

use crate::Manifest;

/// One `[[portal]]` entry: `id = "seats"`, `label = "Your seats"`, `href = "/me"`, ...
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalEntry {
    /// `[a-z0-9][a-z0-9-]*`, at most 48 bytes, unique within the manifest.
    pub id: String,
    /// At most 60 characters.
    pub label: String,
    /// Same-origin path: starts with one `/`, `[A-Za-z0-9/_.-]`, no `..`, at most 128 bytes.
    pub href: String,
    /// One line under the label, at most 160 characters.
    pub blurb: Option<String>,
    /// Kit icon name (no URL, no markup).
    pub icon: Option<String>,
    /// Sort key (lower first; ties by label).
    pub order: Option<i32>,
    /// One of this plugin's own permissions (`<id>.<name>`); absent = every signed-in user.
    pub perm: Option<String>,
}

/// A path the portal may link to: same origin, plain characters, no traversal.
pub fn safe_href(h: &str) -> bool {
    let plain = h
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/_.-".contains(&b));
    h.len() <= 128 && h.starts_with('/') && !h.starts_with("//") && !h.contains("..") && plain
}

/// Shape checks for `[[portal]]`.
pub(crate) fn check(m: &Manifest) -> Result<(), String> {
    let own = format!("{}.", m.id.replace('-', "_"));
    for (i, p) in m.portal.iter().enumerate() {
        let what = |s: &str| format!("portal {:?} {s}", p.id);
        if !crate::nav_space::safe_id(&p.id) {
            return Err(what("id must be [a-z0-9][a-z0-9-]*"));
        }
        if p.label.trim().is_empty() || p.label.chars().count() > 60 {
            return Err(what("needs a label of at most 60 characters"));
        }
        if p.blurb.as_ref().is_some_and(|b| b.chars().count() > 160) {
            return Err(what("blurb is over 160 characters"));
        }
        if !safe_href(&p.href) {
            return Err(what("href must be a same-origin path"));
        }
        if p.icon
            .as_ref()
            .is_some_and(|i| !crate::nav_space::safe_id(i))
        {
            return Err(what("icon must be a kit icon name"));
        }
        if p.perm.as_ref().is_some_and(|q| !q.starts_with(&own)) {
            return Err(what(&format!("perm must be one of this plugin's ({own}*)")));
        }
        if m.portal[..i].iter().any(|q| q.id == p.id) {
            return Err(what("declared twice"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    const HEAD: &str = "id = \"nocturne-events\"\nname = \"Nocturne events\"\n\
                        version = \"0.1.0\"\napi = \"1.0\"\nkind = \"feature\"\n";

    fn parse(p: &str) -> Result<Manifest, crate::Error> {
        Manifest::parse(&format!("{HEAD}{p}")).map(|(m, _)| m)
    }

    #[test]
    fn portal_is_optional_and_parses() {
        assert!(parse("").unwrap().portal.is_empty());
        let m = parse(
            "[[portal]]\nid = \"tickets\"\nlabel = \"Your tickets\"\nhref = \"/tickets/mine\"\n\
             blurb = \"Shows you hold\"\nicon = \"ticket\"\norder = 5\nperm = \"nocturne_events.attend\"\n",
        )
        .unwrap();
        assert_eq!(m.portal[0].href, "/tickets/mine");
        assert_eq!(m.portal[0].order, Some(5));
    }

    #[test]
    fn bad_entries_are_refused() {
        let e = |x: &str| format!("[[portal]]\nid = \"a\"\nlabel = \"A\"\n{x}");
        for bad in [
            "href = \"https://elsewhere.example/\"",
            "href = \"//elsewhere.example/x\"",
            "href = \"/a/../admin\"",
            "href = \"/a?x=<b>\"",
            "href = \"javascript:alert(1)\"",
            "href = \"/a\"\nperm = \"settings.edit\"",
            "href = \"/a\"\nicon = \"<svg>\"",
            "href = \"/a\"\nonclick = \"x\"",
        ] {
            assert!(parse(&e(bad)).is_err(), "{bad}");
        }
        let dup = format!("{}{}", e("href = \"/a\"\n"), e("href = \"/b\"\n"));
        assert!(parse(&dup).is_err());
        assert!(parse("[[portal]]\nid = \"a\"\nlabel = \" \"\nhref = \"/a\"\n").is_err());
    }
}
