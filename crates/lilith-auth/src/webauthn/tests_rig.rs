//! Shared test rig: migrated temp database, one owner, manual clock, passkey service.

use std::sync::Arc;

use lilith_store::{migrate, Conn, Store, Ulid};

use super::softkey::SoftKey;
use super::*;
use crate::rbac;

pub(super) const ORIGIN: &str = "https://nocturne.test";
pub(super) const T0: i64 = 1_790_000_000_000;

/// An audit hook that accepts everything (RBAC is not under test here).
#[derive(Debug)]
pub(super) struct NoAudit;

impl rbac::AuditHook for NoAudit {
    fn record(&self, _c: &Conn<'_>, _e: &rbac::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Everything a test needs; keep `_dir` alive for the temp database.
#[derive(Debug)]
pub(super) struct Rig {
    pub _dir: tempfile::TempDir,
    pub store: Store,
    pub clock: ManualClock,
    pub pk: Passkeys,
    pub owner: Ulid,
}

pub(super) fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    let mut migs = rbac::migrations().unwrap();
    migs.extend(migrations().unwrap());
    migrate::run(&path, &migs).unwrap();
    let store = Store::open(&path).unwrap();
    let owner = rbac::in_tx(&store, |c| {
        rbac::create_first_owner(c, &NoAudit, "Nocturne Owner")
    })
    .unwrap();
    let clock = ManualClock::at(T0);
    let cfg = Config {
        rp_id: "nocturne.test".into(),
        rp_name: "Nocturne".into(),
        origin: ORIGIN.parse().unwrap(),
    };
    let pk = Passkeys::new(&cfg, Arc::new(clock.clone())).unwrap();
    Rig {
        _dir: dir,
        store,
        clock,
        pk,
        owner,
    }
}

/// Register `key` for `user`; returns the passkey id.
pub(super) fn enroll(r: &Rig, key: &mut SoftKey, user: Ulid) -> Result<Ulid> {
    let (ch, ccr) = r.pk.start_registration(&r.store, user)?;
    let resp = key.register(&ccr);
    r.pk.finish_registration(&r.store, ch, &resp, "Nocturne laptop")
}
