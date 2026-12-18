//! The walled store handle plugin crates hold instead of the raw [`Store`]
//! (SECURITY-REVIEW-1 P9). The host builds it with the plugin's table prefix; every
//! [`read`](PluginStore::read) and [`write`](PluginStore::write) runs under
//! [`Conn::walled`], so own-tables-only is enforced, not a convention. The plugin can
//! neither change the prefix nor reach the inner [`Store`].
//!
//! Cross-owner work stays with the host: reads go through host port traits the plugin
//! defines, and the audit row a change must commit with runs through a host-installed
//! [`AuditSink`] on the same transaction, after the walled closure (never inside it).

use std::sync::Arc;

use crate::authorizer::WallError;
use crate::query::Conn;
use crate::{Error, Result, Store};

/// One audit event a plugin change commits with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub actor: String,
    pub action: String,
    pub target: String,
    pub data: String,
}

/// Host code that appends an [`AuditEvent`] on the change's own (unwalled) connection.
pub type AuditSink = Arc<dyn Fn(&Conn<'_>, &AuditEvent) -> Result<()> + Send + Sync>;

/// A store handle walled to one plugin prefix. Cheap to clone.
#[derive(Clone)]
pub struct PluginStore {
    store: Store,
    prefix: String,
    audit: Option<AuditSink>,
}

impl std::fmt::Debug for PluginStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginStore")
            .field("prefix", &self.prefix)
            .field("audit", &self.audit.is_some())
            .finish()
    }
}

impl PluginStore {
    /// Host side: wall `store` to `prefix` (a lower-case identifier ending in `_`).
    pub fn new(store: Store, prefix: &str) -> Result<Self> {
        let ok = prefix.len() >= 2
            && prefix.ends_with('_')
            && prefix
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !ok {
            return Err(Error::BadIdent(prefix.to_string()));
        }
        Ok(Self {
            store,
            prefix: prefix.to_string(),
            audit: None,
        })
    }

    /// Host side: the sink [`write_audited`](Self::write_audited) appends through.
    pub fn with_audit(mut self, sink: AuditSink) -> Self {
        self.audit = Some(sink);
        self
    }

    /// The table prefix this handle is walled to.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Walled read work in a deferred transaction.
    pub fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.read(|c| unwall(c.walled(&self.prefix, f)))
    }

    /// Walled write work in a `BEGIN IMMEDIATE` transaction; a refused statement rolls
    /// the whole transaction back.
    pub fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.write(|c| unwall(c.walled(&self.prefix, f)))
    }

    /// Walled write work whose event (if any) is appended through the host's audit sink
    /// in the same transaction: both commit or neither does. Without a sink installed,
    /// an event is refused (rolled back) rather than silently dropped.
    pub fn write_audited<T>(
        &self,
        f: impl FnOnce(&Conn<'_>) -> Result<(T, Option<AuditEvent>)>,
    ) -> Result<T> {
        self.store.write(|c| {
            let (v, ev) = unwall(c.walled(&self.prefix, f))?;
            if let Some(ev) = ev {
                let Some(sink) = &self.audit else {
                    return Err(Error::Refused("no audit sink installed".into()));
                };
                sink(c, &ev)?;
            }
            Ok(v)
        })
    }
}

fn unwall<T>(r: std::result::Result<T, WallError>) -> Result<T> {
    match r {
        Ok(v) => Ok(v),
        Err(WallError::Denied(why)) => Err(Error::Refused(format!("plugin wall: {why}"))),
        Err(WallError::Store(e)) => Err(e),
    }
}
