//! Moderation rig: comments with moderation wired to a live role table (moderator set
//! changes take effect on the next call), a joined-at map, and the real kernel audit
//! chain in a temp-dir database.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use lilith_kernel::audit;
use lilith_plugin_community::{AuditEvent, Comments, ModPorts};
use lilith_store::{migrate, Store};
use tempfile::TempDir;

use super::{rig_with, Manual, ADA, BO};

/// A moderator.
pub const MO: &str = "member-mo";
/// A brand-new member (joined at the rig's start time).
pub const NEWBIE: &str = "member-newbie";
const DAY: i64 = 86_400_000;

pub struct ModRig {
    pub c: Comments,
    pub clock: Manual,
    pub audit: Store,
    /// Live role table: members in here can moderate.
    pub mods: Arc<Mutex<Vec<String>>>,
    _dir: TempDir,
}

impl ModRig {
    /// Rows on the audit chain.
    pub fn audit_rows(&self) -> i64 {
        self.audit
            .read(|c| c.one::<(i64,)>("SELECT COUNT(*) FROM audit_log", []))
            .unwrap()
            .0
    }

    /// The chain verifies end to end.
    pub fn audit_ok(&self) -> bool {
        matches!(
            audit::verify(&self.audit).unwrap(),
            audit::Verdict::Intact { .. }
        )
    }
}

pub fn modrig(name: &str) -> ModRig {
    let (c, clock) = rig_with(name, &[ADA, BO, MO, NEWBIE]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.db");
    migrate::run(&path, &[audit::migration().unwrap()]).unwrap();
    let store = Store::open(&path).unwrap();
    let mods = Arc::new(Mutex::new(vec![MO.to_string()]));
    let start = clock.now();
    let joined: HashMap<&str, i64> = [(ADA, start - 30 * DAY), (BO, start - 30 * DAY)]
        .into_iter()
        .chain([(MO, start - 300 * DAY), (NEWBIE, start)])
        .collect();
    let m = mods.clone();
    let a = store.clone();
    let ports = ModPorts {
        can_moderate: Arc::new(move |who: &str| m.lock().unwrap().iter().any(|x| x == who)),
        joined_at: Arc::new(move |who: &str| joined.get(who).copied()),
        audit: Arc::new(move |e: &AuditEvent<'_>| {
            let ev = audit::Event {
                actor: e.actor,
                action: e.action,
                target: e.target,
                data: e.data,
            };
            audit::append(&a, ev).map(|_| ()).map_err(|e| e.to_string())
        }),
    };
    ModRig {
        c: c.with_moderation(ports),
        clock,
        audit: store,
        mods,
        _dir: dir,
    }
}
