//! Kernel path for `seal:<purpose>` (M8-04b): `Plugins::ctx` over the real vault, plus a
//! test-only adapter in the shape of mail's `lists::Sealer` (the recipe in notes/sdk.md).

use lilith_sdk::caps::{Denied, Seal, SealPort, DENIED_ACTION};
use lilith_vault::{MasterKey, Vault};

use crate::plugins::ports::VaultSecrets;
use crate::plugins::ports_tests::{Fx, NOTES};

const ADDR: &[u8] = b"reader@nocturne.example";

fn notes() -> String {
    NOTES.replace(
        "\"storage:notes\"",
        "\"storage:notes\", \"seal:subscribers\"",
    )
}

/// Mail-shaped sealer (infallible MAC) over one granted `Seal`.
trait Sealer: Send + Sync {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String>;
    fn mac(&self, domain: &str, data: &[u8]) -> [u8; 32];
}
struct HostSealer<'a>(Seal<'a>);
impl Sealer for HostSealer<'_> {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.0.seal(plain).map_err(|e| e.to_string())
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.0.open(sealed).map_err(|e| e.to_string())
    }
    /// A failed MAC must never verify or collide: random bytes, not zeros.
    fn mac(&self, domain: &str, data: &[u8]) -> [u8; 32] {
        self.0.mac(domain, data).unwrap_or_else(|_| {
            let (a, b) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
            let mut out = [0u8; 32];
            out[..16].copy_from_slice(a.as_bytes());
            out[16..].copy_from_slice(b.as_bytes());
            out
        })
    }
}

#[test]
fn roundtrip_through_ctx_and_adapter() {
    let fx = Fx::new(&notes());
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let s = HostSealer(ctx.seal("subscribers").unwrap());
    let blob = s.seal(ADDR).unwrap();
    assert!(!blob.windows(ADDR.len()).any(|w| w == ADDR));
    assert_eq!(s.open(&blob).unwrap(), ADDR);
    assert_eq!(s.mac("lookup", ADDR), s.mac("lookup", ADDR));
    assert_ne!(s.mac("lookup", ADDR), s.mac("token", ADDR));
    // The scoped context reaches the same port.
    let scoped = fx.plugins.scoped("nocturne-notes", &fx.host).unwrap();
    assert_eq!(
        scoped
            .ctx()
            .seal("subscribers")
            .unwrap()
            .open(&blob)
            .unwrap(),
        ADDR
    );
    assert!(fx.audit_rows().is_empty());
}

#[test]
fn ungranted_purpose_is_refused_and_audited() {
    let fx = Fx::new(&notes());
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let err = ctx.seal("outbox").err().unwrap();
    assert!(matches!(err.denied(), Some(Denied::Seal(_))), "{err}");
    let rows = fx.audit_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, "plugin:nocturne-notes");
    assert_eq!(rows[0].1, DENIED_ACTION);
    assert_eq!(rows[0].2, "seal:outbox");
}

#[test]
fn other_plugin_or_purpose_cannot_open() {
    let fx = Fx::new(&notes());
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let blob = ctx.seal("subscribers").unwrap().seal(ADDR).unwrap();
    let port: &dyn SealPort = &fx.host.secrets;
    assert!(port.open("nocturne-mail", "subscribers", &blob).is_err());
    assert!(port.open("nocturne-notes", "outbox", &blob).is_err());
    let e = port
        .open("nocturne-mail", "subscribers", &blob)
        .unwrap_err();
    assert!(!e.contains("nocturne.example"), "{e}");
    let mac = |p, u| port.mac(p, u, "lookup", ADDR).unwrap();
    assert_ne!(
        mac("nocturne-notes", "subscribers"),
        mac("nocturne-mail", "subscribers")
    );
    assert_ne!(
        mac("nocturne-notes", "subscribers"),
        mac("nocturne-notes", "outbox")
    );
}

#[test]
fn mac_and_blobs_survive_a_restart() {
    let fx = Fx::new(&notes());
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let seal = ctx.seal("subscribers").unwrap();
    let (blob, mac) = (seal.seal(ADDR).unwrap(), seal.mac("lookup", ADDR).unwrap());
    let master = MasterKey::load(fx.dir.path()).unwrap();
    let again = VaultSecrets(Vault::open(fx.store.clone(), master).unwrap());
    assert_eq!(
        again
            .mac("nocturne-notes", "subscribers", "lookup", ADDR)
            .unwrap(),
        mac
    );
    let pt = again.open("nocturne-notes", "subscribers", &blob).unwrap();
    assert_eq!(pt, ADDR);
}

#[test]
fn disabled_plugin_gets_no_seal() {
    let fx = Fx::new(&notes());
    fx.plugins.disable("nocturne-notes").unwrap();
    assert!(fx.plugins.ctx("nocturne-notes", &fx.host).is_err());
}
