//! W3-05a fixture: 12 Nocturne plugins (60 nav entries, one panel each) from the
//! `*.toml` manifests beside this file, enabled straight in `kernel_plugins` with their
//! permissions registered live, plus one user per role (6 built-in + custom `clerk`)
//! and a moderator scoped to a single panel.

use std::sync::Arc;

use lilith_auth::rbac::{self, PermDecl};
use lilith_sdk::{Manifest, Panel, Plugin};
use lilith_store::params;
use lilithd::audit::ChainHook;
use lilithd::{app, ui};

use super::rig::{rig, Rig, Who};

const FILES: [&str; 12] = [
    "desk", "news", "mod", "counter", "fulfil", "finance", "help", "brand", "growth", "release",
    "fleet", "tools",
];

struct Fx {
    text: &'static str,
    panels: Vec<Panel>,
}

impl Plugin for Fx {
    fn manifest(&self) -> &'static str {
        self.text
    }
    fn panels(&self) -> Vec<Panel> {
        self.panels.clone()
    }
}

/// The scoped moderator's one panel (a registered `admin` subtree root).
pub const SCOPED_PANEL: &str = "nocturne-mod-queue";

pub struct World {
    pub r: Rig,
    pub owner: Who,
    pub by_role: Vec<(&'static str, Who)>,
    pub scoped: Who,
}

fn load(name: &str) -> (Fx, Manifest) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spaces");
    let text: &'static str =
        String::leak(std::fs::read_to_string(dir.join(format!("{name}.toml"))).unwrap());
    let (m, _) = Manifest::parse(text).unwrap();
    let panels = m
        .nav
        .iter()
        .map(|n| Panel {
            id: n.id.clone(),
            title: n.label.clone(),
        })
        .collect();
    (Fx { text, panels }, m)
}

/// Boot, install the fixture plugins, and sign in one user per role.
pub fn world() -> World {
    let mut r = rig();
    let owner = r.owner();
    let mut fx: Vec<Arc<dyn Plugin>> = Vec::new();
    let st = r.booted.state.clone();
    for name in FILES {
        let (p, m) = load(name);
        let decls: Vec<PermDecl> = m
            .permissions
            .iter()
            .map(|d| PermDecl {
                id: d.id.clone(),
                default_roles: d.default_roles.clone(),
            })
            .collect();
        rbac::in_tx(&st.store, |c| {
            let q = "INSERT INTO kernel_plugins (id, enabled, version) VALUES (?1, 1, ?2)";
            c.execute(q, params![m.id, m.version])?;
            rbac::register_plugin(c, &m.id, &decls)
        })
        .unwrap();
        fx.push(Arc::new(p));
    }
    r.booted.state.compiled = Arc::new(fx);
    r.app = app(
        &r.booted,
        ui::Assets::load(&r.dir.path().join("dist")).unwrap(),
    );
    let o = owner.user;
    let ids = rbac::in_tx(&st.store, |c| {
        rbac::create_role(c, &ChainHook, o, "clerk", &["nocturne_finance.view"])?;
        rbac::define_scope(c, &ChainHook, o, "admin", SCOPED_PANEL)?;
        let mut ids = Vec::new();
        for role in [
            "admin",
            "editor",
            "moderator",
            "support",
            "member",
            "clerk",
            "member",
        ] {
            ids.push(rbac::create_user(
                c,
                &ChainHook,
                o,
                &format!("Nocturne {role}"),
                role,
            )?);
        }
        let scoped = ids[6];
        rbac::assign_role(
            c,
            &ChainHook,
            o,
            scoped,
            "moderator",
            Some(("admin", SCOPED_PANEL)),
            None,
        )?;
        Ok(ids)
    })
    .unwrap();
    let roles = ["admin", "editor", "moderator", "support", "member", "clerk"];
    let by_role = roles
        .iter()
        .zip(&ids)
        .map(|(role, u)| (*role, r.who(*u)))
        .collect();
    let scoped = r.who(ids[6]);
    let own = r.who(o);
    World {
        r,
        owner: own,
        by_role,
        scoped,
    }
}
