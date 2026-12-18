//! `[[space]]` (card W3-05a, Ariadne): a named work area (Moderation, Counter, ...).
//! Core ships `home` and `settings`; a plugin declares every space it adds or joins
//! (joining = the same id; the host merges by id). Each `[[nav]]` entry names its space.

use serde::Deserialize;

use crate::Manifest;

/// Spaces the host always knows; a plugin may join them without declaring them.
pub const BUILTIN_SPACES: &[&str] = &["home", "settings"];

/// One `[[space]]`: `id = "moderation"`, `label = "Moderation"`, `landing = "queue"`, ...
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    /// `[a-z0-9][a-z0-9-]*`, at most 48 bytes; not a built-in space id.
    pub id: String,
    pub label: String,
    /// Kit icon name (no URL, no markup).
    pub icon: Option<String>,
    /// The `[[nav]]` id a user opens first in this space (else its first visible entry).
    pub landing: Option<String>,
    /// Sort key among spaces (lower first; ties by label).
    pub order: Option<i32>,
    /// Built-in or custom roles that land in this space by default (role presets).
    #[serde(default)]
    pub home_for: Vec<String>,
}

pub(crate) fn safe_id(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= 48
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// Shape checks: safe unique ids, labels, a landing in its own space, and every
/// `[[nav]]` space either built-in or declared here.
pub(crate) fn check(m: &Manifest) -> Result<(), String> {
    for (i, s) in m.spaces.iter().enumerate() {
        if !safe_id(&s.id) || BUILTIN_SPACES.contains(&s.id.as_str()) {
            return Err(format!("space id {:?} is not allowed", s.id));
        }
        if s.label.trim().is_empty() {
            return Err(format!("space {:?} needs a label", s.id));
        }
        if m.spaces[..i].iter().any(|q| q.id == s.id) {
            return Err(format!("space {:?} declared twice", s.id));
        }
        if let Some(l) = &s.landing {
            let here = m.nav.iter().any(|n| &n.id == l && space_of(m, n) == s.id);
            if !here {
                return Err(format!(
                    "space {:?} landing {l:?} is not one of its entries",
                    s.id
                ));
            }
        }
        if s.home_for.iter().any(|r| !safe_id(r)) {
            return Err(format!("space {:?} has a bad home_for role", s.id));
        }
    }
    for n in &m.nav {
        let sp = space_of(m, n);
        if !BUILTIN_SPACES.contains(&sp) && !m.spaces.iter().any(|s| s.id == sp) {
            return Err(format!("nav {:?} names unknown space {sp:?}", n.id));
        }
    }
    Ok(())
}

/// The space an entry lives in: its own `space`, else the plugin's first declared
/// space, else `home`.
pub fn space_of<'a>(m: &'a Manifest, n: &'a crate::NavEntry) -> &'a str {
    n.space
        .as_deref()
        .or(m.spaces.first().map(|s| s.id.as_str()))
        .unwrap_or("home")
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    const HEAD: &str = "id = \"nocturne-mod\"\nname = \"Nocturne moderation\"\n\
                        version = \"0.1.0\"\napi = \"1.0\"\nkind = \"feature\"\n";

    fn parse(t: &str) -> Result<Manifest, crate::Error> {
        Manifest::parse(&format!("{HEAD}{t}")).map(|(m, _)| m)
    }

    #[test]
    fn spaces_are_optional_and_default_home() {
        let m = parse("[[nav]]\nid = \"a\"\nlabel = \"A\"\n").unwrap();
        assert!(m.spaces.is_empty());
        assert_eq!(super::space_of(&m, &m.nav[0]), "home");
    }

    #[test]
    fn declared_space_parses_and_entries_join_it() {
        let m = parse(
            "[[space]]\nid = \"moderation\"\nlabel = \"Moderation\"\nlanding = \"queue\"\n\
             order = 30\nhome_for = [\"moderator\"]\n\
             [[nav]]\nid = \"queue\"\nlabel = \"Queue\"\n\
             [[nav]]\nid = \"prefs\"\nlabel = \"Prefs\"\nspace = \"settings\"\n",
        )
        .unwrap();
        assert_eq!(m.spaces[0].home_for, vec!["moderator"]);
        assert_eq!(super::space_of(&m, &m.nav[0]), "moderation");
        assert_eq!(super::space_of(&m, &m.nav[1]), "settings");
    }

    #[test]
    fn bad_spaces_are_refused() {
        let sp = "[[space]]\nid = \"m\"\nlabel = \"M\"\n";
        assert!(parse(&format!("{sp}{sp}")).is_err(), "duplicate");
        assert!(parse("[[space]]\nid = \"home\"\nlabel = \"H\"\n").is_err());
        assert!(parse("[[space]]\nid = \"M x\"\nlabel = \"M\"\n").is_err());
        assert!(parse("[[space]]\nid = \"m\"\nlabel = \" \"\n").is_err());
        assert!(parse(&format!("{sp}landing = \"nope\"\n")).is_err());
        assert!(parse("[[nav]]\nid = \"a\"\nlabel = \"A\"\nspace = \"ghost\"\n").is_err());
        assert!(parse(&format!("{sp}url = \"/x\"\n")).is_err());
    }
}
