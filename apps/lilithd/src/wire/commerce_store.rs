//! The commerce shop over a walled store handle (SECURITY-REVIEW-1 P9): the host fixes
//! the `commerce_` prefix, installs the kernel audit chain as the handle's sink, and
//! answers the one cross-owner read (a member's profile email) through [`Profiles`].
//! The plugin never holds the raw [`Store`].

use std::sync::Arc;

use lilith_plugin_commerce::{Commerce, Config, MemberEmails};
use lilith_store::{AuditSink, PluginStore, Store};

/// Commerce's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "commerce_";

/// The member email port: a read of the members' own table on the host store.
#[derive(Debug, Clone)]
pub struct Profiles(pub Store);

impl MemberEmails for Profiles {
    fn email(&self, member: &str) -> Option<String> {
        let q = "SELECT email FROM member_profiles WHERE user_id = ?1";
        let row = self.0.read(|c| c.opt::<(Option<String>,)>(q, [member]));
        row.ok().flatten().and_then(|(e,)| e)
    }
}

/// Staff writes: one kernel chain event on the change's own write connection, after
/// the walled change. The chain stores JSON, so the plugin's free-text detail travels
/// as `{"detail": ...}`.
fn audit() -> AuditSink {
    Arc::new(|c, e| {
        let data = serde_json::json!({ "detail": e.data }).to_string();
        crate::audit::append_on(c, &e.actor, &e.action, &e.target, &data)
    })
}

/// The shop over `store`: walled to [`PREFIX`], audited to the kernel chain, member
/// emails through [`Profiles`].
pub fn shop(store: &Store) -> Commerce {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("commerce prefix");
    Commerce::new(handle.with_audit(audit()), Config::default())
        .with_members(Arc::new(Profiles(store.clone())))
}
