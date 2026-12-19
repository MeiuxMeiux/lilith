//! Y16-01 the clients registry service: create, edit (a new revision, nothing updated),
//! timeline, licence state, input checks. Names stay out of the audit chain and leases.

use std::sync::{Arc, Mutex};

use crate::common;

use common::{Fx, NOW, PRODUCT, YEAR};
use licensing::{lease_for, signer, Clients, Keys, NewClient, Terms};
use lilith_store::{AuditEvent, AuditSink, PluginStore};

pub type Seen = Arc<Mutex<Vec<AuditEvent>>>;
pub const NAME: &str = "Nocturne Studio West";

pub fn svc(fx: &Fx) -> (Keys, Clients, Seen) {
    let seen = Seen::default();
    let log = seen.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        log.lock().unwrap().push(e.clone());
        Ok(())
    });
    let store = PluginStore::new(fx.store.clone(), "licensing_").unwrap();
    let keys = Keys::new(store.with_audit(sink), Arc::new(|| NOW));
    (keys.clone(), keys.clients(), seen)
}

pub fn form(name: &str) -> NewClient {
    NewClient {
        name: name.into(),
        plan: "studio".into(),
        skin: "nocturne".into(),
        channel: "stable".into(),
        ..NewClient::default()
    }
}

pub fn key(keys: &Keys, expires: i64) -> (String, String) {
    let (product, plan, label) = (PRODUCT.into(), "studio".into(), String::new());
    let n = licensing::NewKey {
        product,
        plan,
        seats: 2,
        expires,
        label,
    };
    let i = keys.issue("owner", &n).unwrap();
    (i.key_id, i.key.display())
}

#[test]
fn create_edit_and_timeline_keep_every_revision() {
    let fx = Fx::new();
    let (_, c, seen) = svc(&fx);
    let id = c.create("owner", &form(NAME)).unwrap();
    assert!(id.starts_with("cl_") && !id.contains("nocturne"));
    let mut f = form(NAME);
    f.plan = "agency".into();
    f.brand = "nocturne-night".into();
    c.edit("admin", &id, &f).unwrap();
    let (row, activity) = c.detail(&id).unwrap();
    assert_eq!((row.name.as_str(), row.plan.as_str()), (NAME, "agency"));
    assert_eq!(row.licence, "none");
    assert_eq!(activity.len(), 2);
    assert_eq!(activity[0].action, "edited");
    assert_eq!(activity[0].changed, ["plan", "brand"]);
    assert_eq!(activity[0].actor, "admin");
    assert_eq!(activity[1].changed, ["name", "plan", "skin", "channel"]);
    let (revs,): (i64,) = fx
        .store
        .read(|q| q.one("SELECT COUNT(*) FROM licensing_client_revs", ()))
        .unwrap();
    assert_eq!(revs, 2, "an edit is a new row");
    let seen = seen.lock().unwrap();
    let acts: Vec<_> = seen.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(acts, ["licensing.client.create", "licensing.client.edit"]);
    assert!(seen
        .iter()
        .all(|e| !e.data.contains(NAME) && e.target == id));
    assert_eq!(c.list().unwrap().len(), 1);
}

#[test]
fn licence_link_shows_state_and_never_reaches_a_lease() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    signer::ensure(&ctx, NOW).unwrap();
    let (keys, c, _) = svc(&fx);
    let (kid, typed) = key(&keys, NOW + YEAR);
    let mut f = form(NAME);
    f.licence = kid.to_uppercase();
    let id = c.create("owner", &f).unwrap();
    assert_eq!(c.detail(&id).unwrap().0.licence, "active");
    let lease = lease_for(&ctx, &typed, "device-a", Terms::default(), NOW).unwrap();
    assert!(!format!("{lease:?}").contains(NAME));
    keys.revoke("owner", &kid, "moved").unwrap();
    assert_eq!(c.list().unwrap()[0].licence, "revoked");
    let (old, _) = key(&keys, NOW + 60);
    f.licence = old;
    c.edit("owner", &id, &f).unwrap();
    let later = Clients::new(
        PluginStore::new(fx.store.clone(), "licensing_").unwrap(),
        Arc::new(|| NOW + 3600),
    );
    assert_eq!(later.detail(&id).unwrap().0.licence, "expired");
}
