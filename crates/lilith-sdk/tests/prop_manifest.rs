//! Q13-02b: `plugin.toml` parsing over random text (valid skeleton + mutations; see
//! prop_gen/toml.rs). Parse never panics: it returns a typed error, or a manifest whose
//! ids, permissions, nav and spaces pass the crate's own documented rules.
mod prop_gen;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use lilith_sdk::{space_of, ApiVersion, Manifest, API, BUILTIN_SPACES};
use prop_gen::run;
use prop_gen::toml::manifest;

const ROLES: &[&str] = &["admin", "editor", "moderator", "support", "member"];

/// `[a-z][a-z0-9-]*`, <= 48 bytes, no trailing or doubled `-` (plugin id).
fn plugin_id(s: &str) -> bool {
    s.len() <= 48
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !s.ends_with('-')
        && !s.contains("--")
}

/// `[a-z0-9][a-z0-9-]*`, <= 48 bytes (nav, space, role ids).
fn safe(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// `requires`/`secrets`/`settings` (Q13-02c): `[a-z0-9][a-z0-9_.-]*` <= 48, no `..`.
fn name(s: &str) -> bool {
    let ok = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    s.len() <= 48
        && s.bytes().next().is_some_and(ok)
        && !s.contains("..")
        && s.bytes().all(|c| ok(c) || b"_.-".contains(&c))
}

fn perm(p: &str, prefix: &str) -> bool {
    let seg = |g: &str| {
        g.starts_with(|c: char| c.is_ascii_lowercase())
            && g.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    };
    p.len() <= 64 && p.starts_with(prefix) && p.split('.').count() >= 2 && p.split('.').all(seg)
}

fn holds(m: &Manifest) -> Result<(), String> {
    let uniq = |ids: Vec<&String>| (1..ids.len()).all(|i| !ids[..i].contains(&ids[i]));
    let prefix = format!("{}.", m.id.replace('-', "_"));
    let api = ApiVersion::parse(&m.api).ok_or("api unparsed")?;
    let list = |xs: &Vec<String>, f: fn(&str) -> bool| {
        xs.len() <= 64 && xs.iter().all(|x| f(x)) && uniq(xs.iter().collect())
    };
    #[rustfmt::skip]
    let checks = [
        ("id", plugin_id(&m.id)),
        ("requires", list(&m.requires, plugin_id) && !m.requires.contains(&m.id)),
        ("secrets", list(&m.secrets, name)),
        ("settings", m.settings.as_deref().is_none_or(name)),
        ("name/version", !m.name.trim().is_empty() && !m.version.trim().is_empty()),
        ("api major", api.major == API.major),
        ("egress caps", m.egress.keys().all(|c| m.capabilities.contains(c))),
        ("budget", m.budget.as_ref().is_none_or(|b| b.default_cap == 0)),
        ("perm ids", m.permissions.iter().all(|p| perm(&p.id, &prefix))),
        ("perm uniq", uniq(m.permissions.iter().map(|p| &p.id).collect())),
        ("perm roles", m.permissions.iter().flat_map(|p| &p.default_roles)
            .all(|r| ROLES.contains(&r.as_str()))),
        ("nav ids", m.nav.iter().all(|n| safe(&n.id) && !n.label.trim().is_empty())),
        ("nav uniq", uniq(m.nav.iter().map(|n| &n.id).collect())),
        ("space ids", m.spaces.iter()
            .all(|s| safe(&s.id) && !BUILTIN_SPACES.contains(&s.id.as_str()))),
        ("space uniq", uniq(m.spaces.iter().map(|s| &s.id).collect())),
        ("space roles", m.spaces.iter().flat_map(|s| &s.home_for).all(|r| safe(r))),
        ("nav space", m.nav.iter().all(|n| {
            let sp = space_of(m, n);
            BUILTIN_SPACES.contains(&sp) || m.spaces.iter().any(|s| s.id == sp)
        })),
        ("landing", m.spaces.iter().all(|s| s.landing.as_ref()
            .is_none_or(|l| m.nav.iter().any(|n| &n.id == l && space_of(m, n) == s.id)))),
    ];
    match checks.iter().find(|(_, ok)| !ok) {
        Some((what, _)) => Err(format!("accepted manifest breaks {what}: {m:?}")),
        None => Ok(()),
    }
}

#[test]
fn random_plugin_toml_is_refused_or_valid() {
    let ok = AtomicUsize::new(0);
    run("plugin_toml", |r| {
        let text = manifest(r);
        match Manifest::parse(&text) {
            Ok((m, _)) => {
                ok.fetch_add(1, Relaxed);
                holds(&m).map_err(|e| format!("{e}\n--- toml\n{text}"))?;
                let again = Manifest::parse(&text).map(|(m2, _)| m2 == m);
                again
                    .unwrap_or(false)
                    .then_some(())
                    .ok_or("parse not deterministic".into())
            }
            Err(e) if e.to_string().is_empty() => Err("empty error message".into()),
            Err(_) => Ok(()),
        }
    });
    let n = ok.into_inner();
    eprintln!("plugin_toml: {n} accepted");
    assert!(n > 0, "generator never produced a valid manifest");
}

#[test]
fn clean_skeleton_parses() {
    let text = "id = \"nocturne-chat\"\nname = \"Chat\"\nversion = \"0.1.0\"\napi = \"1.0\"\n\
                kind = \"feature\"\n[[nav]]\nid = \"rooms\"\nlabel = \"Rooms\"\n";
    let (m, w) = Manifest::parse(text).unwrap();
    assert!(w.is_empty() && holds(&m).is_ok());
}
