//! One desk write on the walled store handle (SECURITY-REVIEW-1 P9). The closure gets a
//! [`Tx`]: the walled connection (it derefs to [`Conn`]) plus the one audit event the
//! change records. The handle's host sink appends that event on the same transaction
//! after the walled closure, so change, log row and audit row commit together or not
//! at all.

use std::cell::RefCell;
use std::ops::Deref;

use lilith_store::{AuditEvent, Conn};

use crate::desk::Desk;
use crate::error::{Error, Result};

/// The walled connection of one desk write and the audit event it will commit with.
pub(crate) struct Tx<'a, 'c> {
    conn: &'a Conn<'c>,
    ev: RefCell<Option<AuditEvent>>,
}

impl<'c> Deref for Tx<'_, 'c> {
    type Target = Conn<'c>;
    fn deref(&self) -> &Conn<'c> {
        self.conn
    }
}

impl Tx<'_, '_> {
    /// Stage the write's audit event (one per write; a second is a bug, refused).
    pub(crate) fn audit(&self, ev: AuditEvent) -> Result<()> {
        let mut slot = self.ev.borrow_mut();
        if slot.is_some() {
            return Err(Error::Audit("one audit event per desk write".into()));
        }
        *slot = Some(ev);
        Ok(())
    }
}

impl Desk {
    /// One walled `BEGIN IMMEDIATE` write; a typed error rolls it back and is returned
    /// as is; a refused audit append rolls it back as [`Error::Audit`].
    pub(crate) fn write<T>(&self, f: impl FnOnce(&Tx<'_, '_>) -> Result<T>) -> Result<T> {
        let (mut typed, mut done) = (None, false);
        let r = self.store.write_audited(|c| {
            let tx = Tx {
                conn: c,
                ev: RefCell::new(None),
            };
            match f(&tx) {
                Ok(v) => {
                    done = true;
                    Ok((v, tx.ev.into_inner()))
                }
                Err(Error::Store(e)) => Err(e),
                Err(e) => {
                    typed = Some(e);
                    Err(lilith_store::Error::Refused("desk: rolled back".into()))
                }
            }
        });
        match (r, typed) {
            (_, Some(e)) => Err(e),
            (Ok(v), None) => Ok(v),
            (Err(e), None) if done => Err(Error::Audit(e.to_string())),
            (Err(e), None) => Err(e.into()),
        }
    }
}
