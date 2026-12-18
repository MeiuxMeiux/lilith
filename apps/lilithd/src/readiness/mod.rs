//! DD-14 setup readiness (product-neutral). Plugins register named checks (id, label, fix link,
//! fn -> green, or red with a reason) and guarded switches (key, label, the check ids they
//! need). A switch cannot be turned on while any needed check is red; the owner may override
//! (step-up, a reason, audited) and the switch then stays listed with its red checks.
//! A product adds its own to-do rows in `site/settings/readiness.toml` ([`product`]).
//! The registry belongs to one app ([`Readiness`], a field of `AppState`): plugins register on
//! its handle at boot; re-registering an id replaces it. A check that panics or errs counts red. Routes: `wire/readiness.rs`.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::state::AppState;

mod eval;
pub mod product;
pub mod store;

pub use eval::red;

/// Green (`Ok`) or red with a plain-words reason.
pub type Verdict = Result<(), String>;
type CheckFn = Arc<dyn Fn(&AppState) -> Verdict + Send + Sync>;

#[derive(Clone)]
pub struct Check {
    pub id: String,
    pub label: String,
    /// A safe admin link (`#/...` or `/admin...`), or empty.
    pub fix: String,
    run: CheckFn,
}

impl std::fmt::Debug for Check {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Check")
            .field("id", &self.id)
            .field("fix", &self.fix)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    pub key: String,
    pub label: String,
    pub needs: Vec<String>,
}

/// One check, run now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: String,
    pub label: String,
    pub fix: String,
    pub ok: bool,
    pub reason: String,
}

#[derive(Default)]
struct Registry {
    checks: BTreeMap<String, Check>,
    switches: BTreeMap<String, Switch>,
}

/// One app's registry (clones share it).
#[derive(Clone, Default)]
pub struct Readiness(Arc<RwLock<Registry>>);

impl std::fmt::Debug for Readiness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Readiness")
    }
}

impl Readiness {
    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Registry> {
        self.0.write().unwrap_or_else(|p| p.into_inner())
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Registry> {
        self.0.read().unwrap_or_else(|p| p.into_inner())
    }

    /// Register (or replace) check `id`.
    pub fn check<F>(&self, id: &str, label: &str, fix: &str, f: F)
    where
        F: Fn(&AppState) -> Verdict + Send + Sync + 'static,
    {
        let c = Check {
            id: id.into(),
            label: label.into(),
            fix: safe_fix(fix),
            run: Arc::new(f),
        };
        self.write().checks.insert(id.into(), c);
    }

    /// Register (or replace) the guarded switch `key`, needing the checks `needs`.
    pub fn switch(&self, key: &str, label: &str, needs: &[&str]) {
        let s = Switch {
            key: key.into(),
            label: label.into(),
            needs: needs.iter().map(|n| n.to_string()).collect(),
        };
        self.write().switches.insert(key.into(), s);
    }
}

/// Only `#/...` and `/admin...` links survive; anything else is blanked.
fn safe_fix(fix: &str) -> String {
    let ok = (fix.starts_with("#/")
        || fix == "/admin"
        || fix.starts_with("/admin/")
        || fix.starts_with("/admin#"))
        && !fix.contains(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>'));
    if ok {
        fix.into()
    } else {
        String::new()
    }
}

/// Every check (registered, then the product's), run now, in id order.
pub fn checks(st: &AppState) -> Vec<Status> {
    let mut all: BTreeMap<String, Check> = st.readiness.read().checks.clone();
    let (pc, _) = product::load(&st.data);
    for c in pc {
        all.entry(c.id.clone()).or_insert(c);
    }
    all.values().map(|c| eval::run(st, c)).collect()
}

/// Every switch (registered, then the product's), in key order.
pub fn switches(st: &AppState) -> Vec<Switch> {
    let mut all = st.readiness.read().switches.clone();
    for s in product::load(&st.data).1 {
        all.entry(s.key.clone()).or_insert(s);
    }
    all.into_values().collect()
}
