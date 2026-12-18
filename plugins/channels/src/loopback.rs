//! The loopback adapter: delivers into memory instead of a platform. It is the first
//! adapter (dev previews, "say it to chat" dry runs, the adapter conformance tests) and
//! the reference for real ones: idempotent per idem key, caps configurable, failures
//! scriptable. Nothing leaves the process.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use crate::contract::{Adapter, Caps, Health, Outbound, Receipt, SendError};

#[derive(Debug, Default)]
struct State {
    delivered: Vec<Outbound>,
    seen: BTreeMap<String, String>,
    script: VecDeque<SendError>,
    health: Option<Health>,
}

/// In-memory adapter of kind `kind` with `caps`.
#[derive(Debug)]
pub struct Loopback {
    kind: String,
    caps: Caps,
    state: Mutex<State>,
}

impl Loopback {
    pub fn new(kind: &str, caps: Caps) -> Self {
        Self {
            kind: kind.to_owned(),
            caps,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The next deliveries fail with these errors, in order.
    pub fn fail_next(&self, errs: impl IntoIterator<Item = SendError>) {
        self.state().script.extend(errs);
    }

    pub fn set_health(&self, h: Health) {
        self.state().health = Some(h);
    }

    /// Everything delivered so far (each idem key once).
    pub fn delivered(&self) -> Vec<Outbound> {
        self.state().delivered.clone()
    }
}

impl Adapter for Loopback {
    fn kind(&self) -> &str {
        &self.kind
    }
    fn caps(&self) -> Caps {
        self.caps
    }
    fn transmit(&self, m: &Outbound) -> Result<Receipt, SendError> {
        let mut s = self.state();
        if let Some(e) = s.script.pop_front() {
            return Err(e);
        }
        if let Some(id) = s.seen.get(&m.idem_key) {
            return Ok(Receipt {
                external_id: id.clone(),
            });
        }
        let id = format!("loop-{}", s.delivered.len() + 1);
        s.seen.insert(m.idem_key.clone(), id.clone());
        s.delivered.push(m.clone());
        Ok(Receipt { external_id: id })
    }
    fn health(&self) -> Health {
        self.state().health.unwrap_or(Health::Ok)
    }
}
