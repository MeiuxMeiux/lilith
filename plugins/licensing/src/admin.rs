//! The owner's side: list, detail, issue and revoke over a store handle walled to
//! `licensing_`. Issue and revoke each carry one audit event in the same transaction;
//! neither the event nor any row holds the human key (only its hash and public id).

use std::sync::Arc;

use lilith_store::{AuditEvent, PluginStore};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::issue::{self, Issued};
use crate::key::HumanKey;
use crate::rows::{KeyRow, LeaseRow, LEASES, LIST, ONE};
use crate::Error;

/// Unix seconds.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Longest product, plan, label and reason, in bytes.
const MAX_NAME: usize = 64;
const MAX_NOTE: usize = 200;
/// Most devices one key may carry.
pub const MAX_SEATS: u32 = 100_000;

/// What the owner fills in to issue a key.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewKey {
    pub product: String,
    pub plan: String,
    pub seats: u32,
    /// Unix seconds.
    pub expires: i64,
    #[serde(default)]
    pub label: String,
}

/// The admin service.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds a clock closure
pub struct Keys {
    store: PluginStore,
    now: Clock,
}

/// Printable, within `max` bytes, and not a license key pasted into the wrong field.
fn text(s: &str, max: usize, why: &'static str) -> Result<String, Error> {
    let s = s.trim();
    if s.len() > max || s.chars().any(char::is_control) {
        return Err(Error::Invalid(why));
    }
    if HumanKey::parse(s).is_ok() {
        return Err(Error::Invalid("that text is a license key"));
    }
    Ok(s.to_string())
}

fn event(actor: &str, action: &str, key_id: &str, data: Value) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: key_id.into(),
        data: data.to_string(),
    })
}

impl Keys {
    pub fn new(store: PluginStore, now: Clock) -> Self {
        Self { store, now }
    }

    /// The clients registry over the same store and clock (Y16-01).
    pub fn clients(&self) -> crate::Clients {
        crate::Clients::new(self.store.clone(), self.now.clone())
    }

    /// Every key, newest first, with the seats in use right now.
    pub fn list(&self) -> Result<Vec<KeyRow>, Error> {
        let now = (self.now)();
        Ok(self.store.read(|c| c.all(LIST, [now]))?)
    }

    /// One key and its leases, newest first.
    pub fn detail(&self, key_id: &str) -> Result<(KeyRow, Vec<LeaseRow>), Error> {
        let now = (self.now)();
        let (key, leases) = self.store.read(|c| {
            let key: Option<KeyRow> = c.opt(ONE, (now, key_id))?;
            Ok((key, c.all(LEASES, (now, key_id))?))
        })?;
        Ok((key.ok_or(Error::UnknownKey)?, leases))
    }

    /// The newest public key text: what an app embeds to check a lease.
    pub fn public_key(&self) -> Result<String, Error> {
        let q = "SELECT public_key FROM licensing_signers ORDER BY id DESC LIMIT 1";
        let row: Option<(String,)> = self.store.read(|c| c.opt(q, ()))?;
        row.map(|r| r.0).ok_or(Error::NoSigner)
    }

    /// A new key; the caller shows `Issued::key` once, it is stored nowhere.
    pub fn issue(&self, actor: &str, n: &NewKey) -> Result<Issued, Error> {
        let now = (self.now)();
        let product = text(&n.product, MAX_NAME, "product is up to 64 characters")?;
        let plan = text(&n.plan, MAX_NAME, "plan is up to 64 characters")?;
        let label = text(&n.label, MAX_NOTE, "label is up to 200 characters")?;
        if n.seats > MAX_SEATS {
            return Err(Error::Invalid("seats is at most 100000"));
        }
        issue::check((&product, &plan), n.seats, n.expires, now)?;
        let key = HumanKey::generate()?;
        let key_id = key.key_id();
        let hash = key.hash().to_vec();
        self.store.write_audited(|c| {
            c.execute(
                issue::INSERT_KEY,
                (&key_id, &hash, &product, &plan, n.seats, n.expires, now),
            )?;
            if !label.is_empty() {
                c.execute(
                    "INSERT INTO licensing_labels (key_id, label, actor, created_at) \
                     VALUES (?1, ?2, ?3, ?4)",
                    (&key_id, &label, actor, now),
                )?;
            }
            let data = json!({"product": product, "plan": plan, "seats": n.seats,
                "expires": n.expires});
            Ok(((), event(actor, "licensing.issue", &key_id, data)))
        })?;
        Ok(Issued { key, key_id })
    }

    /// Revoke once: a new row, the key row stays. Renewals stop at once.
    pub fn revoke(&self, actor: &str, key_id: &str, reason: &str) -> Result<(), Error> {
        let now = (self.now)();
        let reason = text(reason, MAX_NOTE, "reason is up to 200 characters")?;
        self.store.write_audited(|c| {
            let Some(key) = c.opt::<KeyRow>(ONE, (now, key_id))? else {
                return Ok((Err(Error::UnknownKey), None));
            };
            if key.revoked_at.is_some() {
                return Ok((Err(Error::Revoked), None));
            }
            c.execute(issue::INSERT_REVOCATION, (key_id, &reason, now))?;
            let data = json!({"reason": reason});
            Ok((Ok(()), event(actor, "licensing.revoke", key_id, data)))
        })?
    }
}
