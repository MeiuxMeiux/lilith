//! Soft delete (PLAN section 6): rows people wrote get `deleted_at`, never a hard delete.
//! Tables need `id TEXT PRIMARY KEY`, `updated_at` and `deleted_at` (nullable) columns.

use crate::guard::ident;
use crate::{Conn, Error, Result, Ulid};

/// UTC timestamp in SQL, millisecond resolution, ISO-8601.
pub const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";

/// Mark one row deleted. Returns `NotFound` if it is missing or already deleted.
pub fn delete(c: &Conn<'_>, table: &str, id: Ulid) -> Result<()> {
    let t = ident(table)?;
    let sql = format!(
        "UPDATE {t} SET deleted_at = {NOW}, updated_at = {NOW} WHERE id = ?1 AND deleted_at IS NULL"
    );
    one_row(c.execute(&sql, [id])?)
}

/// Undo a soft delete. Returns `NotFound` if it is missing or not deleted.
pub fn restore(c: &Conn<'_>, table: &str, id: Ulid) -> Result<()> {
    let t = ident(table)?;
    let sql = format!(
        "UPDATE {t} SET deleted_at = NULL, updated_at = {NOW} WHERE id = ?1 AND deleted_at IS NOT NULL"
    );
    one_row(c.execute(&sql, [id])?)
}

/// Whether a row exists and is soft-deleted.
pub fn is_deleted(c: &Conn<'_>, table: &str, id: Ulid) -> Result<bool> {
    let t = ident(table)?;
    let sql = format!("SELECT deleted_at IS NOT NULL FROM {t} WHERE id = ?1");
    Ok(c.one::<(bool,)>(&sql, [id])?.0)
}

fn one_row(n: usize) -> Result<()> {
    if n == 1 {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}
