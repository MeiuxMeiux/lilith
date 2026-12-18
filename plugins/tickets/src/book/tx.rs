//! Read and write wrappers: one transaction each, errors come back typed.

use lilith_store::{AuditEvent, Conn};

use super::Book;
use crate::{Error, Result};

impl Book {
    /// Now, from the book's clock (milliseconds).
    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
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

    /// [`write`](Self::write) whose staged event (if any) the handle's host sink
    /// appends after the walled closure, in the same transaction.
    pub(super) fn write_audited<T>(
        &self,
        f: impl FnOnce(&Conn<'_>) -> Result<(T, Option<AuditEvent>)>,
    ) -> Result<T> {
        let mut typed = None;
        let r = self.store.write_audited(|c| {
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
