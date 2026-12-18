//! `kernel_packs`: one row per install, never deleted. Exactly one `active` row per pack
//! id at most; `prev` links an install to the one it superseded so uninstall can restore.

use lilith_store::{migrate, params, Conn, FromRow, Store};

use super::Reject;

/// Migration owner id in `_migrations`.
pub const PLUGIN: &str = "kernel-packs";

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS kernel_packs (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    pack_id TEXT NOT NULL,
    version TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    digest TEXT NOT NULL,
    signer TEXT,
    trusted INTEGER NOT NULL DEFAULT 0,
    dir TEXT NOT NULL,
    prev INTEGER REFERENCES kernel_packs(seq),
    state TEXT NOT NULL CHECK (state IN ('active', 'superseded', 'uninstalled')),
    installed_at INTEGER NOT NULL
)";

/// The additive migration that creates the table (run via `migrate::run`).
pub fn migration() -> Result<migrate::Migration, migrate::Error> {
    migrate::Migration::new(PLUGIN, 1, SCHEMA)
}

/// One install as recorded. `signer` is the fingerprint shown in the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub seq: i64,
    pub id: String,
    pub version: String,
    pub kind: String,
    pub name: String,
    pub digest: String,
    pub signer: Option<String>,
    pub trusted: bool,
    pub dir: String,
    pub prev: Option<i64>,
    pub state: String,
}

impl FromRow for Installed {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            seq: r.get(0)?,
            id: r.get(1)?,
            version: r.get(2)?,
            kind: r.get(3)?,
            name: r.get(4)?,
            digest: r.get(5)?,
            signer: r.get(6)?,
            trusted: r.get(7)?,
            dir: r.get(8)?,
            prev: r.get(9)?,
            state: r.get(10)?,
        })
    }
}

const COLS: &str =
    "SELECT seq, pack_id, version, kind, name, digest, signer, trusted, dir, prev, state FROM kernel_packs";

pub(super) fn active_in(c: &Conn<'_>, id: &str) -> lilith_store::Result<Option<Installed>> {
    c.opt(
        &format!("{COLS} WHERE pack_id = ?1 AND state = 'active'"),
        params![id],
    )
}

/// The active install of `id`, if any.
pub fn active(store: &Store, id: &str) -> Result<Option<Installed>, Reject> {
    Ok(store.read(|c| active_in(c, id))?)
}

/// Every install row, oldest first (history for the panel).
pub fn list(store: &Store) -> Result<Vec<Installed>, Reject> {
    Ok(store.read(|c| c.all(&format!("{COLS} ORDER BY seq"), []))?)
}

/// Supersede the active row (if any) and insert `row` as active with `prev` linked.
pub(super) fn record(c: &Conn<'_>, row: &Installed, now: i64) -> lilith_store::Result<Installed> {
    let prev = active_in(c, &row.id)?;
    if let Some(p) = &prev {
        c.execute(
            "UPDATE kernel_packs SET state = 'superseded' WHERE seq = ?1",
            params![p.seq],
        )?;
    }
    c.execute(
        "INSERT INTO kernel_packs (pack_id, version, kind, name, digest, signer, trusted, dir,
         prev, state, installed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'active', ?10)",
        params![
            row.id,
            row.version,
            row.kind,
            row.name,
            row.digest,
            row.signer,
            row.trusted,
            row.dir,
            prev.as_ref().map(|p| p.seq),
            now
        ],
    )?;
    active_in(c, &row.id)?.ok_or(lilith_store::Error::NotFound)
}

/// Mark the active row uninstalled and reactivate its `prev`. Returns (removed, restored).
pub(super) fn unrecord(
    c: &Conn<'_>,
    id: &str,
) -> lilith_store::Result<Option<(Installed, Option<Installed>)>> {
    let Some(cur) = active_in(c, id)? else {
        return Ok(None);
    };
    c.execute(
        "UPDATE kernel_packs SET state = 'uninstalled' WHERE seq = ?1",
        params![cur.seq],
    )?;
    if let Some(p) = cur.prev {
        c.execute(
            "UPDATE kernel_packs SET state = 'active' WHERE seq = ?1 AND state = 'superseded'",
            params![p],
        )?;
    }
    Ok(Some((cur, active_in(c, id)?)))
}
