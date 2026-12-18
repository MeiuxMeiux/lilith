//! `lilith new` inputs: flags over a brief file, all checked (lowercase, no path chars).

use super::plugins;
use super::rules::{valid_domain, valid_name, TARGETS};
use serde::Deserialize;
use std::path::PathBuf;

/// Optional brief file (`--brief file.toml`); flags win over it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    pub name: Option<String>,
    pub domain: Option<String>,
    pub plugins: Option<Vec<String>>,
    pub skin: Option<String>,
    pub targets: Option<Vec<String>>,
    pub profile: Option<String>,
    pub kit: Option<String>,
    pub artist: Option<super::kit_brief::Artist>,
}

/// Validated inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct Opts {
    pub name: String,
    pub domain: String,
    pub plugins: Vec<String>,
    pub skin: String,
    pub targets: Vec<String>,
    pub profile: String,
    pub organs: Vec<String>,
    pub kit: Option<String>,
    pub artist: Option<super::kit_brief::Artist>,
    pub dir: PathBuf,
    /// How generated crates link lilith: a checkout path (W3-01) or git + tag (REL-14).
    pub lilith: super::link::Link,
    pub json: bool,
    pub yes: bool,
    pub git: bool,
}

fn list(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect()
}

/// Drop repeats, keeping first-seen order.
fn uniq(v: &mut Vec<String>) {
    let mut seen = Vec::new();
    v.retain(|x| {
        !seen.contains(x) && {
            seen.push(x.clone());
            true
        }
    });
}

/// Parse the words after `lilith new`. Err is a usage message (exit 2).
pub fn parse(args: &[String]) -> Result<Opts, String> {
    let (mut name, mut domain, mut plugins, mut skin, mut targets) = (None, None, None, None, None);
    let (mut profile, mut lilith, mut kit) = (None, Vec::new(), None);
    let (mut dir, mut brief, mut json, mut yes, mut git) = (None, None, false, false, true);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--domain" => domain = Some(val()?),
            "--plugins" => plugins = Some(list(&val()?)),
            "--skin" => skin = Some(val()?),
            "--targets" => targets = Some(list(&val()?)),
            "--profile" => profile = Some(val()?),
            "--kit" => kit = Some(val()?),
            "--brief" => brief = Some(val()?),
            "--lilith-path" | "--lilith-git" | "--lilith-tag" => lilith.push((a.clone(), val()?)),
            "--dir" => dir = Some(PathBuf::from(val()?)),
            "--json" => json = true,
            "--yes" => yes = true,
            "--no-git" => git = false,
            s if s.starts_with('-') => return Err(format!("unknown flag {s}")),
            s if name.is_none() => name = Some(s.to_string()),
            s => return Err(format!("unexpected argument {s:?}")),
        }
    }
    let b: Brief = match brief {
        Some(p) => {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("brief {p}: {e}"))?;
            toml::from_str(&text).map_err(|e| format!("brief {p}: {e}"))?
        }
        None => Brief::default(),
    };
    let name = name.or(b.name).ok_or("missing <name>")?;
    if !valid_name(&name) {
        return Err(format!(
            "bad name {name:?}: use [a-z][a-z0-9-]*, at most 48 bytes, no path characters"
        ));
    }
    let domain = domain.or(b.domain).unwrap_or(format!("{name}.example"));
    if !valid_domain(&domain) {
        return Err(format!(
            "bad domain {domain:?}: lowercase labels a-z 0-9 '-', 2+ labels"
        ));
    }
    let targets = targets.or(b.targets).map(|mut t| {
        uniq(&mut t);
        t
    });
    if let Some(t) = &targets {
        if t.is_empty() || t.iter().any(|t| !TARGETS.contains(&t.as_str())) {
            let all = TARGETS.join(",");
            return Err(format!("targets must be a non-empty subset of {all}"));
        }
    }
    let kit = super::kit::pick(kit.or(b.kit))?;
    let mut plugins = plugins.or(b.plugins).or(super::kit::preset(kit.as_deref()));
    if let Some(p) = plugins.as_mut() {
        uniq(p);
        if let Some(p) = p.iter().find(|p| !plugins::known(p)) {
            return Err(format!("unknown plugin {p:?}; known: {}", plugins::list()));
        }
        *p = plugins::closure(p);
    }
    let plan = super::profile::plan(profile.or(b.profile), targets.as_deref(), plugins)?;
    super::kit::fits(kit.as_deref(), &plan.organs)?;
    let artist = super::kit_brief::take(b.artist, kit.as_deref())?;
    let skin = super::kit_skins::check(skin.or(b.skin).unwrap_or("vesper".into()))?;
    if !valid_name(&skin) {
        return Err(format!("bad skin {skin:?}: use [a-z][a-z0-9-]*"));
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from(&name));
    let lilith = super::link::resolve(lilith)?;
    Ok(Opts {
        name,
        domain,
        plugins: plan.plugins,
        skin,
        targets: targets.unwrap_or(plan.targets),
        profile: plan.profile,
        organs: plan.organs,
        kit,
        artist,
        dir,
        lilith,
        json,
        yes,
        git,
    })
}
