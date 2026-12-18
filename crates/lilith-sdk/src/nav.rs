//! `[[nav]]` entries (card H14-01): what a plugin adds to the admin and client shells.
//! The shell builds its menu from these entries only; nothing is hard-coded there.
//! Every field except `id` and `label` is optional so older manifests still parse.

use serde::Deserialize;

use crate::Manifest;

/// One `[[nav]]` entry: `id = "events"`, `label = "Events"`, `group = "Content"`, ...
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavEntry {
    /// `[a-z0-9][a-z0-9-]*`, at most 48 bytes, unique within the manifest.
    pub id: String,
    pub label: String,
    /// Kit icon name (no URL, no markup).
    pub icon: Option<String>,
    /// Top-level group; the shell files ungrouped entries under "Plugins".
    pub group: Option<String>,
    /// Sort key within the group (lower first; ties by label).
    pub order: Option<i32>,
    /// RBAC permission needed to see the entry; the server re-checks it live.
    pub perm: Option<String>,
    /// Badge source name (a count the shell asks the plugin for), never a literal.
    pub badge: Option<String>,
    /// Extra words the command palette matches.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Space id (W3-05a): built-in `home`/`settings` or a `[[space]]` of this manifest;
    /// absent = the manifest's first space, else `home`.
    pub space: Option<String>,
    /// Element the shell mounts (`li-…`) when it differs from the derived plugin tag.
    pub tag: Option<String>,
}

/// Shape checks for `[[nav]]`: safe ids, non-empty labels, no duplicates.
pub(crate) fn check(m: &Manifest) -> Result<(), String> {
    for (i, n) in m.nav.iter().enumerate() {
        if !crate::nav_space::safe_id(&n.id) {
            return Err(format!("nav id {:?} must be [a-z0-9][a-z0-9-]*", n.id));
        }
        if n.label.trim().is_empty() {
            return Err(format!("nav {:?} needs a label", n.id));
        }
        if n.tag.as_deref().is_some_and(|t| !safe_tag(t)) {
            return Err(format!("nav {:?} tag must be li-[a-z0-9-]*", n.id));
        }
        if m.nav[..i].iter().any(|q| q.id == n.id) {
            return Err(format!("nav {:?} declared twice", n.id));
        }
    }
    crate::nav_space::check(m)
}

/// A custom element name the shell accepts: `li-` then a safe id.
fn safe_tag(t: &str) -> bool {
    t.strip_prefix("li-").is_some_and(crate::nav_space::safe_id) && !t.ends_with('-')
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    const HEAD: &str = "id = \"nocturne-events\"\nname = \"Nocturne events\"\n\
                        version = \"0.1.0\"\napi = \"1.0\"\nkind = \"feature\"\n";

    fn parse(nav: &str) -> Result<Manifest, crate::Error> {
        Manifest::parse(&format!("{HEAD}{nav}")).map(|(m, _)| m)
    }

    #[test]
    fn nav_is_optional() {
        assert!(parse("").unwrap().nav.is_empty());
    }

    #[test]
    fn full_and_minimal_entries_parse() {
        let m = parse(
            "[[nav]]\nid = \"events\"\nlabel = \"Events\"\nicon = \"calendar\"\n\
             group = \"Content\"\norder = 20\nperm = \"nocturne_events.view\"\n\
             badge = \"pending\"\nkeywords = [\"shows\", \"dates\"]\n\
             [[nav]]\nid = \"guests\"\nlabel = \"Guests\"\n",
        )
        .unwrap();
        let (a, b) = (&m.nav[0], &m.nav[1]);
        assert_eq!(a.group.as_deref(), Some("Content"));
        assert_eq!(a.order, Some(20));
        assert_eq!(a.keywords, vec!["shows", "dates"]);
        assert_eq!(
            (b.icon.clone(), b.perm.clone(), b.order, b.space.clone()),
            (None, None, None, None)
        );
        assert!(b.keywords.is_empty());
    }

    #[test]
    fn bad_entries_are_refused() {
        let dup = "[[nav]]\nid = \"a\"\nlabel = \"A\"\n[[nav]]\nid = \"a\"\nlabel = \"B\"\n";
        assert!(parse(dup).is_err());
        assert!(parse("[[nav]]\nid = \"../x\"\nlabel = \"X\"\n").is_err());
        assert!(parse("[[nav]]\nid = \"x\"\nlabel = \" \"\n").is_err());
        assert!(parse("[[nav]]\nid = \"x\"\nlabel = \"X\"\nhref = \"/x\"\n").is_err());
        assert!(parse("[[nav]]\nid = \"x\"\nlabel = \"X\"\ntag = \"script\"\n").is_err());
        let ok = parse("[[nav]]\nid = \"x\"\nlabel = \"X\"\ntag = \"li-x-panel\"\n");
        assert_eq!(ok.unwrap().nav[0].tag.as_deref(), Some("li-x-panel"));
    }
}
