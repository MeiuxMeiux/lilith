//! Helpers for site_modules_sec*: scan the site plugins' `.route("...")` paths from
//! source, read each `plugin.toml` public list, and make a member.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use lilith_auth::rbac;
use lilithd::audit::ChainHook;

use crate::rig::{Rig, Who};

/// The plugins this pass covers (media only when compiled in).
pub fn plugins() -> Vec<&'static str> {
    let mut p = vec!["intake", "calendar", "mail", "curtain"];
    if cfg!(feature = "media") {
        p.push("media");
    }
    p
}

fn root(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(id)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        match p.is_dir() {
            true => walk(&p, out),
            false if p.extension().is_some_and(|x| x == "rs") => out.push(p),
            false => {}
        }
    }
}

/// Every path literal right after `.route(` in `src`, whitespace allowed.
fn routes_in(src: &str) -> Vec<String> {
    src.split(".route(")
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.trim_start().strip_prefix('"')?;
            Some(rest.split('"').next()?.to_string())
        })
        .collect()
}

/// (plugin, path) for every route each covered plugin mounts.
pub fn mounted() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for id in plugins() {
        let mut files = Vec::new();
        walk(&root(id).join("src"), &mut files);
        files.sort();
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap();
            for p in routes_in(&src) {
                if !out.contains(&(id.to_string(), p.clone())) {
                    out.push((id.to_string(), p));
                }
            }
        }
    }
    out
}

/// `"METHOD /path"` entries of `[routes] public` in the plugin's manifest.
pub fn public_list(id: &str) -> Vec<String> {
    let toml = std::fs::read_to_string(root(id).join("plugin.toml")).unwrap();
    let line = toml
        .lines()
        .find(|l| l.trim_start().starts_with("public = ["))
        .unwrap_or("public = []");
    line.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

pub fn public(id: &str, method: &str, path: &str) -> bool {
    public_list(id).contains(&format!("{method} {path}"))
}

/// A concrete URL for a pattern: every `{param}` becomes `1`.
pub fn sample(path: &str) -> String {
    let seg = |s: &str| match s.starts_with('{') {
        true => "1".to_string(),
        false => s.to_string(),
    };
    path.split('/').map(seg).collect::<Vec<_>>().join("/")
}

/// A signed-in member (no staff permission).
pub fn member(r: &Rig, owner: &Who) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne Reader", "member")
    })
    .unwrap();
    r.who(user)
}
