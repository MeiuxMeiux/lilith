//! What enabled plugins contribute, gated live on `kernel_plugins`.

use std::collections::BTreeMap;

use lilith_sdk::{EventHandler, JobHandler, Manifest, Registry};

use super::{gate, manifest, Entry, Error, Plugins};

#[cfg(test)]
#[path = "tests_admit.rs"]
mod tests_admit;

/// Load-time refusals for `m` against the plugins already loaded:
/// - a `[routes] unguarded` entry (BETA-PL-06): every public non-GET needs an Anansi row
///   or a signature, so an open one fails load instead of serving with a boot warning;
/// - a table prefix nesting with a loaded plugin's (`mail_` vs `mail_x_`): the store
///   wall could not tell their tables apart (BETA-PL-03).
pub(super) fn admit(entries: &BTreeMap<String, Entry>, m: &Manifest) -> Result<(), Error> {
    let invalid = |reason| lilith_sdk::Error::Invalid {
        plugin: m.id.clone(),
        reason,
    };
    if let Some(x) = m.routes.unguarded.first() {
        let reason = format!("routes.unguarded {x:?}: give it an anansi row or a signature");
        return Err(invalid(reason).into());
    }
    let p = m.table_prefix();
    for o in entries.values().map(|e| manifest(&e.reg)) {
        let q = o.table_prefix();
        if p.starts_with(&q) || q.starts_with(&p) {
            let reason = format!("table prefix {p} nests with plugin {}'s {q}", o.id);
            return Err(invalid(reason).into());
        }
    }
    Ok(())
}

impl Plugins {
    /// Every plugin's routes under `/p/<id>`, each behind the [`gate`]: live enabled
    /// check, then deny by default (session + CSRF unless `[routes] public`). The host
    /// inserts [`gate::Caller`] per live session. Wrap the result in `http::with_layers`.
    pub fn router(&self) -> axum::Router {
        self.entries.values().fold(axum::Router::new(), |r, e| {
            r.merge(gate::wrap(
                e.reg.router(),
                self.store.clone(),
                manifest(&e.reg),
            ))
        })
    }

    /// Job handlers of the plugins enabled right now.
    pub fn jobs(&self) -> Result<Vec<JobHandler>, Error> {
        self.collect(|r| r.jobs())
    }

    /// Job kinds of the plugins loaded but disabled right now (none an enabled plugin
    /// also handles): a worker holds these queued instead of failing them (SEC1-P4).
    pub fn held_kinds(&self) -> Result<Vec<String>, Error> {
        let live: Vec<String> = self.jobs()?.into_iter().map(|h| h.kind).collect();
        let mut out = Vec::new();
        for id in &self.order {
            if !self.is_enabled(id)? {
                for k in self.entries[id].reg.jobs().into_iter().map(|h| h.kind) {
                    if !live.contains(&k) && !out.contains(&k) {
                        out.push(k);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Event handlers of the plugins enabled right now.
    pub fn events(&self) -> Result<Vec<EventHandler>, Error> {
        self.collect(|r| r.events())
    }

    fn collect<T>(&self, f: impl Fn(&Registry) -> Vec<T>) -> Result<Vec<T>, Error> {
        let mut out = Vec::new();
        for id in &self.order {
            if self.is_enabled(id)? {
                out.extend(f(&self.entries[id].reg));
            }
        }
        Ok(out)
    }
}
