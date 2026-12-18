//! The shelf handle: the walled `releases_` store, the clock, the unlock attempt
//! limiter, and the typed read/write wrappers every shelf method uses.

use std::fmt;
use std::sync::Arc;

use axum::extract::Request;

use lilith_store::{Conn, PluginStore};

use crate::strikes::{Client, Gate};
use crate::{Clock, Error, Result};

/// The store side of the plugin. Cheap to clone.
#[derive(Clone)]
pub struct Shelf {
    pub(crate) store: PluginStore,
    pub(crate) clock: Clock,
    pub(crate) gate: Arc<Gate>,
}

impl fmt::Debug for Shelf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shelf").finish_non_exhaustive()
    }
}

impl Shelf {
    /// A shelf over the host-built walled `releases_` handle.
    pub fn new(store: PluginStore, clock: Clock) -> Self {
        Self {
            store,
            clock,
            gate: Arc::new(Gate::new()),
        }
    }

    /// The requesting client, as the limiter keys it.
    pub(crate) fn client(&self, req: &Request) -> Client {
        self.gate.client(req)
    }

    /// `Some(retry ms)` while `c` has no strikes left; checking costs nothing.
    pub(crate) fn blocked(&self, c: Client) -> Option<u64> {
        self.gate.blocked(c, (self.clock)())
    }

    /// Charge `c` for one refused code; good codes are never charged.
    pub(crate) fn strike(&self, c: Client) {
        self.gate.strike(c, (self.clock)());
    }

    pub(crate) fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.read(|c| Ok(f(c)))?
    }

    /// One write; any error rolls it back and comes back typed.
    pub(crate) fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        let mut typed = None;
        let r = self.store.write(|c| {
            f(c).map_err(|e| match e {
                Error::Store(s) => s,
                e => {
                    let msg = e.to_string();
                    typed = Some(e);
                    lilith_store::Error::Refused(msg)
                }
            })
        });
        match (r, typed) {
            (Ok(v), _) => Ok(v),
            (Err(_), Some(e)) => Err(e),
            (Err(e), None) => Err(e.into()),
        }
    }
}
