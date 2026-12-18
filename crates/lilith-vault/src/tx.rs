//! Store transactions whose body returns a [`VaultError`]. A vault error rolls the
//! transaction back (the store only rolls back on its own error type) and is returned
//! as itself.

use lilith_store::{Conn, Store};

use crate::{Result, VaultError};

fn run<T>(store: &Store, writable: bool, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut caught = None;
    let body = |c: &Conn<'_>| {
        f(c).map_err(|e| {
            caught = Some(e);
            lilith_store::Error::Refused("vault rollback".into())
        })
    };
    let out = if writable {
        store.write(body)
    } else {
        store.read(body)
    };
    match (out, caught) {
        (Ok(v), _) => Ok(v),
        (Err(_), Some(e)) => Err(e),
        (Err(e), None) => Err(VaultError::Store(e)),
    }
}

/// `BEGIN IMMEDIATE` work; commits only on `Ok`.
pub(crate) fn write<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    run(store, true, f)
}

/// Read-only work in one snapshot.
pub(crate) fn read<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    run(store, false, f)
}
