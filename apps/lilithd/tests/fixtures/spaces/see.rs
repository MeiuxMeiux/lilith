//! W3-05b helpers: expected id sets and the nav assertion for tests/nav_spaces.rs.

use std::collections::BTreeSet;

use super::fx::World;
use super::rig::{parse, Who};
use serde_json::Value;

pub const BUILTIN: [&str; 12] = [
    "keys",
    "skins",
    "fonts",
    "seasons",
    "plugins",
    "plugin-settings",
    "costs",
    "roles",
    "held",
    "onboarding",
    "readiness",
    "site",
];

pub fn ids(set: &[(&str, &[&str])]) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = ["account".to_string()].into();
    for (plugin, entries) in set {
        out.extend(entries.iter().map(|e| format!("nocturne-{plugin}-{e}")));
    }
    out
}

pub async fn nav(w: &World, who: &Who) -> (u16, Value) {
    let (code, _, body) =
        w.r.call("GET", "/admin/api/nav", Some(who), false, None)
            .await;
    (code, parse(&body))
}

pub fn role<'a>(w: &'a World, name: &str) -> &'a Who {
    &w.by_role.iter().find(|(r, _)| *r == name).unwrap().1
}

/// Assert the exact visible id set, the landing space and the rail flag.
pub async fn sees(w: &World, who: &Who, want: BTreeSet<String>, landing: &str, rail: bool) {
    let (code, v) = nav(w, who).await;
    assert_eq!(code, 200, "{v}");
    let got: BTreeSet<String> = v["panels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(got, want);
    assert_eq!(v["landing"], landing);
    assert_eq!(v["rail"], rail);
}

pub fn everything() -> BTreeSet<String> {
    let mut out = ids(&[]);
    for f in std::fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/spaces"
    ))
    .unwrap()
    {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            let (m, _) =
                lilith_sdk::Manifest::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
            out.extend(m.nav.iter().map(|n| format!("{}-{}", m.id, n.id)));
        }
    }
    out.extend(BUILTIN.iter().map(|b| b.to_string()));
    assert_eq!(out.len(), 60 + BUILTIN.len() + 1);
    out
}
