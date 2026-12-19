//! Clients registry (Y16-01): the owner's private list of who runs what. Create and edit
//! each write a NEW revision row with one audit event in the same transaction; nothing is
//! updated or deleted. `keys_slot` is a vault slot name, never a value. A client name is
//! private: it lives only behind `/p/licensing/admin/clients*`, never in a lease or page.

use lilith_store::{AuditEvent, PluginStore};
use serde_json::json;

use crate::admin::Clock;
use crate::clients_form::{clean, Clean};
pub use crate::clients_form::{NewClient, CHANNELS};
use crate::clients_rows::{timeline, Activity, ClientRow, Rev, LIST, ONE, REVS};
use crate::Error;

/// The registry service.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds a clock closure
pub struct Clients {
    store: PluginStore,
    now: Clock,
}

const INSERT_REV: &str = "INSERT INTO licensing_client_revs (client_id, name, plan, skin, \
     brand, keys_slot, channel, key_id, actor, created_at) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULLIF(?8, ''), ?9, ?10)";

fn event(actor: &str, action: &str, id: &str, c: &Clean) -> Option<AuditEvent> {
    // The audit chain carries the ids and plan, not the private name.
    let data = json!({"plan": c.0[1], "channel": c.0[5], "licence": c.0[6]});
    Some(AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: id.into(),
        data: data.to_string(),
    })
}

impl Clients {
    pub fn new(store: PluginStore, now: Clock) -> Self {
        Self { store, now }
    }

    /// Every client, newest first.
    pub fn list(&self) -> Result<Vec<ClientRow>, Error> {
        let now = (self.now)();
        Ok(self.store.read(|c| c.all(LIST, [now]))?)
    }

    /// One client and its timeline, newest first.
    pub fn detail(&self, id: &str) -> Result<(ClientRow, Vec<Activity>), Error> {
        let now = (self.now)();
        let (row, revs) = self.store.read(|c| {
            let row: Option<ClientRow> = c.opt(ONE, (now, id))?;
            Ok((row, c.all::<Rev>(REVS, [id])?))
        })?;
        Ok((row.ok_or(Error::UnknownClient)?, timeline(&revs)))
    }

    /// A new client; returns its id.
    pub fn create(&self, actor: &str, n: &NewClient) -> Result<String, Error> {
        let c = clean(n)?;
        let mut raw = [0u8; 8];
        getrandom::fill(&mut raw)?;
        let id = format!("cl_{}", crate::hex(&raw));
        self.write(actor, &id, &c, true)?;
        Ok(id)
    }

    /// A new revision of an existing client (the whole form).
    pub fn edit(&self, actor: &str, id: &str, n: &NewClient) -> Result<(), Error> {
        let c = clean(n)?;
        self.write(actor, id, &c, false)
    }

    fn write(&self, actor: &str, id: &str, c: &Clean, new: bool) -> Result<(), Error> {
        let now = (self.now)();
        let f = &c.0;
        self.store.write_audited(|db| {
            let known: Option<(i64,)> = db.opt(
                "SELECT created_at FROM licensing_clients WHERE client_id = ?1",
                [id],
            )?;
            if known.is_some() == new {
                return Ok((Err(Error::UnknownClient), None));
            }
            if !f[6].is_empty() {
                let q = "SELECT 1 FROM licensing_keys WHERE key_id = ?1";
                if db.opt::<(i64,)>(q, [&f[6]])?.is_none() {
                    return Ok((Err(Error::UnknownKey), None));
                }
            }
            if new {
                db.execute(
                    "INSERT INTO licensing_clients (client_id, created_at) VALUES (?1, ?2)",
                    (id, now),
                )?;
            }
            let row = (
                id, &f[0], &f[1], &f[2], &f[3], &f[4], &f[5], &f[6], actor, now,
            );
            db.execute(INSERT_REV, row)?;
            let action = if new {
                "licensing.client.create"
            } else {
                "licensing.client.edit"
            };
            Ok((Ok(()), event(actor, action, id, c)))
        })?
    }
}
