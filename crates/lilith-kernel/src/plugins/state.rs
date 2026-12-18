//! Enabled state, stored in `kernel_plugins` and read live on every check.
//! Rows are only inserted or updated; a plugin is never removed from the table.

use lilith_store::{params, Conn, Store};

use super::migrator::Step;

/// Migration owner id for the plugins table.
pub const OWNER: &str = "kernel-plugins";

const V1: &str = "CREATE TABLE IF NOT EXISTS kernel_plugins (
    id TEXT PRIMARY KEY NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    version TEXT NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
)";

/// The plugins table migrations, in order (additive only).
pub fn steps() -> Result<Vec<Step>, lilith_store::migrate::Error> {
    Ok(vec![Step::new(OWNER, 1, V1)?])
}

/// Is `id` enabled right now? Unknown ids are disabled.
pub fn enabled(store: &Store, id: &str) -> lilith_store::Result<bool> {
    let q = "SELECT enabled FROM kernel_plugins WHERE id = ?1";
    let row: Option<(i64,)> = store.read(|c| c.opt(q, params![id]))?;
    Ok(row.is_some_and(|(e,)| e == 1))
}

/// One committed switch, handed to the [`Audit`] callback inside its transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switch<'a> {
    pub id: &'a str,
    pub version: &'a str,
    /// The new state written by this switch.
    pub on: bool,
    /// `"ok"`, or `"refused"` when this is the flip back after `on_enable` refused.
    pub outcome: &'a str,
}

/// Runs on the switch's own connection, so the switch and its audit row commit or roll
/// back together; an `Err` undoes the switch.
pub type Audit<'f> = &'f dyn Fn(&Conn<'_>, Switch<'_>) -> lilith_store::Result<()>;

/// The no-op [`Audit`] (plain `enable`/`disable`).
pub fn no_audit(_: &Conn<'_>, _: Switch<'_>) -> lilith_store::Result<()> {
    Ok(())
}

/// Record the switch; upserts, never deletes.
pub fn set(store: &Store, id: &str, version: &str, on: bool) -> lilith_store::Result<()> {
    let sw = Switch {
        id,
        version,
        on,
        outcome: "ok",
    };
    set_with(store, sw, &no_audit)
}

/// Record the switch and run `audit` in the same write transaction.
pub fn set_with(store: &Store, sw: Switch<'_>, audit: Audit<'_>) -> lilith_store::Result<()> {
    let q = "INSERT INTO kernel_plugins (id, enabled, version) VALUES (?1, ?2, ?3)
        ON CONFLICT (id) DO UPDATE SET enabled = excluded.enabled,
        version = excluded.version, updated_at = unixepoch()";
    store.write(|c| {
        c.execute(q, params![sw.id, sw.on as i64, sw.version])?;
        audit(c, sw)
    })
}
