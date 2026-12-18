//! A2-10 wiring: enable registers `[[permissions]]`, disable makes them inert first,
//! a refusal keeps the plugin disabled; bad declarations fail at load.

use std::sync::{Arc, Mutex};

use lilith_sdk::Plugin;

use super::tests::{load, note, Note};
use super::{Error, PermDecl, PermRegistry, Plugins};

const PERMS: &str = "[[permissions]]\nid = \"nocturne_notes.post\"\n\
                     default_roles = [\"admin\"]\n";

#[derive(Default, Clone)]
struct Fake {
    log: Arc<Mutex<Vec<String>>>,
    refuse: bool,
}

impl PermRegistry for Fake {
    fn register(&self, plugin: &str, perms: &[PermDecl]) -> Result<(), String> {
        if self.refuse {
            return Err("core permission".into());
        }
        let ids: Vec<String> = perms
            .iter()
            .map(|p| format!("{}{:?}", p.id, p.default_roles))
            .collect();
        self.log
            .lock()
            .unwrap()
            .push(format!("register {plugin} {}", ids.join(",")));
        Ok(())
    }
    fn set_active(&self, plugin: &str, on: bool) -> Result<(), String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("active {plugin} {on}"));
        Ok(())
    }
}

fn with_perms(id: &str, extra: &str) -> Arc<dyn Plugin> {
    let n = note(id, &[]);
    let manifest = format!("{}{extra}", n.manifest);
    let sql: &'static str = *n.sql.lock().unwrap();
    Arc::new(Note {
        manifest: Box::leak(manifest.into_boxed_str()),
        sql: Mutex::new(sql),
        kind: n.kind,
    })
}

fn rig(fake: &Fake) -> Plugins {
    let (p, _) = load(vec![with_perms("nocturne-notes", PERMS)]).unwrap();
    p.with_perms(Box::new(fake.clone()))
}

#[test]
fn enable_registers_and_disable_makes_inert_before_the_switch() {
    let fake = Fake::default();
    let p = rig(&fake);
    p.enable("nocturne-notes").unwrap();
    p.disable("nocturne-notes").unwrap();
    assert!(!p.is_enabled("nocturne-notes").unwrap());
    p.enable("nocturne-notes").unwrap();
    assert_eq!(
        *fake.log.lock().unwrap(),
        [
            "register nocturne-notes nocturne_notes.post[\"admin\"]",
            "active nocturne-notes false",
            "register nocturne-notes nocturne_notes.post[\"admin\"]",
        ]
    );
}

#[test]
fn boot_sync_registers_enabled_plugins_only() {
    let fake = Fake::default();
    let p = rig(&fake);
    assert!(p.sync_perms().is_empty(), "nothing enabled, nothing synced");
    assert!(fake.log.lock().unwrap().is_empty());
    p.enable("nocturne-notes").unwrap();
    assert!(p.sync_perms().is_empty());
    let reg = "register nocturne-notes nocturne_notes.post[\"admin\"]";
    assert_eq!(*fake.log.lock().unwrap(), [reg, reg]);
}

#[test]
fn refused_permissions_keep_the_plugin_disabled() {
    let p = rig(&Fake {
        refuse: true,
        ..Fake::default()
    });
    let err = p.enable("nocturne-notes").unwrap_err();
    assert!(
        matches!(&err, Error::Perms { plugin, .. } if plugin == "nocturne-notes"),
        "{err}"
    );
    assert!(!p.is_enabled("nocturne-notes").unwrap());
}

#[test]
fn foreign_or_star_permissions_fail_at_load() {
    for id in ["*", "mail.send", "users.manage", "nocturne_other.post"] {
        let bad = format!("[[permissions]]\nid = {id:?}\n");
        let got = load(vec![with_perms("nocturne-notes", &bad)]);
        assert!(matches!(got, Err(Error::Sdk(_))), "{id}");
    }
    let owner = "[[permissions]]\nid = \"nocturne_notes.x\"\ndefault_roles = [\"owner\"]\n";
    assert!(load(vec![with_perms("nocturne-notes", owner)]).is_err());
}
