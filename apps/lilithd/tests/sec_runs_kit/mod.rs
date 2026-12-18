//! Helpers for sec_runs_*: a booted host with household, waivers, runs and crew on;
//! Nocturne members, dependents, an open run with a fit lead, and a route scanner over
//! those four plugins' sources (day-of routes included: they live in plugins/runs/src).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use lilith_auth::rbac;
use lilithd::audit::ChainHook;

use crate::rig::{self, parse, Rig, Who};

pub const PLUGINS: &[&str] = &["household", "waivers", "runs", "crew"];

/// A fresh host with the four plugins enabled (crew needs runs first).
pub fn boot() -> Rig {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    for id in PLUGINS {
        p.enable(id).unwrap();
    }
    r
}

/// A signed-in user with `role` (member, support, editor or a seeded custom role).
pub fn user(r: &Rig, owner: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state;
    let u = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    })
    .unwrap();
    r.who(u)
}

/// `POST|PUT|DELETE url` with CSRF; asserts `want` and returns the body.
pub async fn ok(r: &Rig, m: &str, url: &str, w: &Who, body: Option<&str>, want: u16) -> String {
    let (code, _, t) = r.call(m, url, Some(w), true, body).await;
    assert_eq!(code, want, "{m} {url}: {t}");
    t
}

/// A dependent of `w` with a sealed note holding `secret`; returns its id.
pub async fn kid(r: &Rig, w: &Who, secret: &str) -> String {
    let kid = r#"{"display_name":"Nocturne Kid","birth_year":2017,"has_allergy":true}"#;
    let t = ok(r, "POST", "/p/household/api/dependents", w, Some(kid), 200).await;
    let id = parse(&t)["id"].as_str().unwrap().to_string();
    let url = format!("/p/household/api/dependents/{id}/notes");
    let body = format!(r#"{{"notes":"{secret}"}}"#);
    ok(r, "PUT", &url, w, Some(&body), 200).await;
    id
}

/// One open run with `seats`, booking on and a fit adult lead (crew caps at 0 without).
pub async fn open_run(r: &Rig, owner: &Who, seats: i64) -> String {
    let tpl = r#"{"name":"Nocturne Friday","weekdays":[5],"start_min":1260,
        "from_day":"2031-06-06","to_day":"2031-06-07","tz":"America/New_York","active":true}"#;
    let url = "/p/runs/api/admin/templates";
    let t = ok(r, "POST", url, owner, Some(tpl), 200).await;
    let id = parse(&t)["data"].as_str().unwrap().to_string();
    let t = ok(r, "POST", &format!("{url}/{id}/generate"), owner, None, 200).await;
    let run = parse(&t)["data"][0].as_str().unwrap().to_string();
    let sw = "/admin/api/switches/booking.enabled"; // A1-05: on before the run opens
    ok(r, "PUT", sw, owner, Some(r#"{"on":true}"#), 200).await;
    let edit = format!("/p/runs/api/admin/runs/{run}");
    let body = format!(r#"{{"open":true,"seats":{seats}}}"#);
    ok(r, "PUT", &edit, owner, Some(&body), 200).await;
    let one = "UPDATE crew_config SET value = '1' WHERE key = 'min_adults'";
    r.booted.state.store.write(|c| c.execute(one, ())).unwrap();
    crew(r, owner, &run, &owner.user.to_string(), "lead").await;
    run
}

/// Add a fit adult crew member linked to host user `uid` and assign them to `run`.
pub async fn crew(r: &Rig, owner: &Who, run: &str, uid: &str, role: &str) {
    let m = format!(r#"{{"name":"Nocturne Crew","tier":"adult","user":"{uid}"}}"#);
    let t = ok(r, "POST", "/p/crew/api/members", owner, Some(&m), 200).await;
    let who = parse(&t)["id"].as_str().unwrap().to_string();
    let cert = r#"{"kind":"background","expires":"2040-01-01"}"#;
    let url = format!("/p/crew/api/members/{who}/certs");
    ok(r, "POST", &url, owner, Some(cert), 200).await;
    let put = format!(r#"{{"member":"{who}","role":"{role}"}}"#);
    let url = format!("/p/crew/api/runs/{run}/crew");
    ok(r, "POST", &url, owner, Some(&put), 200).await;
}

/// Hold a seat on `run` for `dep` as `w`; returns the seat id.
pub async fn hold(r: &Rig, w: &Who, run: &str, dep: &str) -> String {
    let url = format!("/p/runs/api/runs/{run}/hold");
    let body = format!(r#"{{"dependent":"{dep}"}}"#);
    let t = ok(r, "POST", &url, w, Some(&body), 200).await;
    parse(&t)["data"]["id"].as_str().unwrap().to_string()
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

fn root(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(id)
}

/// (plugin, path) of every `.route("...")` literal in the four plugins' sources.
pub fn mounted() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for id in PLUGINS {
        let mut files = Vec::new();
        walk(&root(id).join("src"), &mut files);
        files.sort();
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap();
            for rest in src.split(".route(").skip(1) {
                let rest = rest.trim_start().strip_prefix('"').unwrap_or("");
                let p = rest.split('"').next().unwrap_or("").to_string();
                let row = (id.to_string(), p);
                if !row.1.is_empty() && !out.contains(&row) {
                    out.push(row);
                }
            }
        }
    }
    out
}

/// `"METHOD /path"` is in the plugin manifest's `[routes] public` list.
pub fn public(id: &str, method: &str, path: &str) -> bool {
    let toml = std::fs::read_to_string(root(id).join("plugin.toml")).unwrap();
    let line = toml
        .lines()
        .find(|l| l.trim_start().starts_with("public = ["));
    line.unwrap_or("").contains(&format!("\"{method} {path}\""))
}

/// A concrete URL for a pattern: every `{param}` becomes `1`.
pub fn sample(id: &str, path: &str) -> String {
    let seg = |s: &str| if s.starts_with('{') { "1" } else { s }.to_string();
    let p: Vec<String> = path.split('/').map(seg).collect();
    format!("/p/{id}{}", p.join("/"))
}
