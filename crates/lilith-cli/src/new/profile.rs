//! Profiles (W1-40): a named starting set of organs. A profile is only a starting point;
//! `lilith add <organ>` grows a product later, so the smallest profile that fits wins.

/// House organs every profile carries: light text files, no crates.
const HOUSE: &[&str] = &["tiamat", "leviathan", "jiva"];

/// (profile, organs beyond HOUSE, one-line summary)
pub const PROFILES: &[(&str, &[&str], &str)] = &[
    ("cli", &["cli"], "one std-only binary for Linux boxes"),
    (
        "daemon",
        &["daemon", "bael", "noah"],
        "a long-running worker, no HTTP",
    ),
    (
        "server",
        &["server", "bael", "noah"],
        "an HTTP server with plugins",
    ),
    (
        "site",
        &["server", "site", "brand", "bael", "noah", "thoth"],
        "server + public site + mail",
    ),
    (
        "desktop",
        &["desktop", "hermes", "cli", "thoth"],
        "a Tauri 2 app, update channels, companion cli",
    ),
    ("full", &[], "every organ"),
];

/// The default when `--profile` is not given: what `lilith new` always wrote.
pub const DEFAULT: &str = "site";

pub fn names() -> Vec<&'static str> {
    PROFILES.iter().map(|p| p.0).collect()
}

/// Organ ids of `profile` (before `needs` are resolved), or None if unknown.
pub fn organs(profile: &str) -> Option<Vec<String>> {
    let (_, extra, _) = PROFILES.iter().find(|p| p.0 == profile)?;
    let ids: Vec<&str> = if profile == "full" {
        super::organs::ids()
    } else {
        extra.iter().chain(HOUSE).copied().collect()
    };
    Some(ids.into_iter().map(String::from).collect())
}

/// What a scaffold holds once a profile is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub profile: String,
    /// Resolved organ ids (needs included), in ORGANS order.
    pub organs: Vec<String>,
    pub plugins: Vec<String>,
    /// Targets implied by the organs (used when `--targets` is not given).
    pub targets: Vec<String>,
}

/// Resolve `profile` (default DEFAULT) plus `--targets desktop`, and check that plugins
/// have a server to live in. Plugins default to ["content"] with a server (plus
/// "funnels" with a public site, REL-08), else none.
pub fn plan(
    profile: Option<String>,
    targets: Option<&[String]>,
    plugins: Option<Vec<String>>,
) -> Result<Plan, String> {
    let profile = profile.unwrap_or(DEFAULT.into());
    let mut want = organs(&profile).ok_or(format!(
        "unknown profile {profile:?}; known: {}",
        names().join(", ")
    ))?;
    if targets.is_some_and(|t| t.iter().any(|t| t == "desktop")) {
        want.push("desktop".into());
    }
    let organs: Vec<String> = super::organs::resolve(&want)?
        .iter()
        .map(|o| o.id.to_string())
        .collect();
    let has = |id: &str| organs.iter().any(|o| o == id);
    let plugins = plugins.unwrap_or_else(|| match (has("server"), has("site")) {
        (true, true) => vec!["content".into(), "funnels".into()], // REL-08
        (true, false) => vec!["content".into()],
        _ => Vec::new(),
    });
    if !plugins.is_empty() && !has("server") {
        return Err(format!(
            "profile {profile:?} has no server for plugins; use --profile server or add it later"
        ));
    }
    let implied = [
        ("site", "web"),
        ("desktop", "desktop"),
        ("cli", "cli"),
        ("daemon", "daemon"),
    ];
    let mut targets: Vec<String> = implied
        .iter()
        .filter(|(o, _)| has(o))
        .map(|(_, t)| t.to_string())
        .collect();
    if targets.is_empty() && has("server") {
        targets.push("server".into());
    }
    Ok(Plan {
        profile,
        organs,
        plugins,
        targets,
    })
}

#[cfg(test)]
mod tests {
    use super::plan;

    fn plugins(profile: &str, given: Option<&[&str]>) -> Vec<String> {
        let given = given.map(|g| g.iter().map(|s| s.to_string()).collect());
        plan(Some(profile.into()), None, given).unwrap().plugins
    }

    /// REL-08: a public site gets signup funnels by default; a bare server stays content-only.
    #[test]
    fn site_profiles_get_funnels_and_a_bare_server_does_not() {
        assert_eq!(plugins("site", None), ["content", "funnels"]);
        assert_eq!(plugins("full", None), ["content", "funnels"]);
        assert_eq!(plugins("server", None), ["content"]);
        assert!(plugins("cli", None).is_empty());
        assert_eq!(plugins("site", Some(&["mail"])), ["mail"], "--plugins wins");
    }
}
