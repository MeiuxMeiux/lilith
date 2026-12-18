//! `Ctx::seal` (M8-04b): `seal:<purpose>` grants, audited denials, plugin-bound handles,
//! over the real vault (temp dir) as the seal port.

use lilith_vault::{SecretHandle, Vault};

use super::tests::{Audit, Fx};
use crate::caps::*;
use crate::Manifest;

/// Test seal port: the vault's per-plugin sealing behind the secret port.
struct Sealing<'v>(&'v Vault);
impl SecretPort for Sealing<'_> {
    type Handle = SecretHandle;
    fn handle(&self, name: &str) -> Result<SecretHandle, String> {
        self.0.handle(name).map_err(|e| e.to_string())
    }
    fn seals(&self) -> Option<&dyn SealPort> {
        Some(self)
    }
}
impl SealPort for Sealing<'_> {
    fn seal(&self, plugin: &str, purpose: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.0
            .seal_for(plugin, purpose, plain)
            .map_err(|e| e.to_string())
    }
    fn open(&self, plugin: &str, purpose: &str, sealed: &[u8]) -> Result<Vec<u8>, String> {
        let pt = self.0.open_for(plugin, purpose, sealed);
        pt.map(|p| p.to_vec()).map_err(|e| e.to_string())
    }
    fn mac(&self, plugin: &str, purpose: &str, d: &str, data: &[u8]) -> Result<[u8; 32], String> {
        self.0
            .mac_for(plugin, purpose, d, data)
            .map_err(|e| e.to_string())
    }
}

fn manifest(id: &str, caps: &str) -> Manifest {
    let src = format!(
        "id = \"{id}\"\nname = \"N\"\nversion = \"0.1.0\"\napi = \"1.0\"\n\
         kind = \"feature\"\ncapabilities = [{caps}]\n"
    );
    Manifest::parse(&src).unwrap().0
}

fn ctx<'a>(fx: &'a Fx, s: &'a Sealing<'a>, a: &'a Audit, m: &Manifest) -> Ctx<'a, SecretHandle> {
    let ports = Ports {
        audit: a,
        secrets: s,
        egress: &fx.egress,
        buckets: &fx.buckets,
    };
    Ctx::new(Grants::from_manifest(m).unwrap(), &fx.store, ports)
}

#[test]
fn granted_purpose_roundtrips_and_is_plugin_bound() {
    let fx = Fx::new();
    let (s, audit) = (Sealing(&fx.vault), Audit(fx.store.clone()));
    let a = manifest("nocturne-notes", r#""seal:subscribers", "seal:outbox""#);
    let b = manifest("nocturne-mail", r#""seal:subscribers""#);
    let (ca, cb) = (ctx(&fx, &s, &audit, &a), ctx(&fx, &s, &audit, &b));
    let sub = ca.seal("subscribers").unwrap();
    let blob = sub.seal(b"reader@nocturne.example").unwrap();
    assert_eq!(sub.open(&blob).unwrap(), b"reader@nocturne.example");
    assert!(
        cb.seal("subscribers").unwrap().open(&blob).is_err(),
        "other plugin"
    );
    assert!(
        ca.seal("outbox").unwrap().open(&blob).is_err(),
        "other purpose"
    );
    let mac = |c: &Ctx<'_, _>, p| c.seal(p).unwrap().mac("lookup", b"x").unwrap();
    assert_ne!(mac(&ca, "subscribers"), mac(&cb, "subscribers"));
    assert_ne!(mac(&ca, "subscribers"), mac(&ca, "outbox"));
    assert_eq!(mac(&ca, "subscribers"), mac(&ca, "subscribers"));
    assert!(format!("{sub:?}").contains("subscribers"));
}

#[test]
fn ungranted_purpose_is_refused_and_audited() {
    let fx = Fx::new();
    let (s, audit) = (Sealing(&fx.vault), Audit(fx.store.clone()));
    let m = manifest("nocturne-notes", r#""seal:subscribers""#);
    let c = ctx(&fx, &s, &audit, &m);
    let err = c.seal("outbox").err().unwrap();
    assert!(
        matches!(err.denied(), Some(Denied::Seal(p)) if p == "outbox"),
        "{err}"
    );
    let rows = fx.audit_rows();
    let want = ("plugin:nocturne-notes", DENIED_ACTION, "seal:outbox");
    assert!(rows
        .iter()
        .any(|(a, b, t)| (a.as_str(), b.as_str(), t.as_str()) == want));
}

#[test]
fn host_without_seal_port_is_a_backend_error() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let (m, _) = Manifest::parse(super::tests::MANIFEST).unwrap();
    let mut m2 = m.clone();
    m2.capabilities.push("seal:subscribers".into());
    let ports = Ports {
        audit: &audit,
        secrets: &fx.vault,
        egress: &fx.egress,
        buckets: &fx.buckets,
    };
    let c = Ctx::new(Grants::from_manifest(&m2).unwrap(), &fx.store, ports);
    assert!(matches!(c.seal("subscribers"), Err(CapError::Backend(_))));
}
