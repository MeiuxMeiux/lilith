//! Community plugin wiring (W4-04): comments over the host store with ports answered
//! live (lineage by walking content's public `Tree::get`, membership and handles from
//! lilith-auth), and the public tree + vote routes behind [`HostGate`] (session cookie,
//! `x-csrf-token`, `community.vote` read from RBAC on every request, like the mail gate).
//! Routes mount at `/p/community/*` through the kernel gate: disabled = 404, rows kept.
//! W4-04d wires moderation ([`mod_ports`]) so `/p/community/mod/*` serves.
//! No host post route is wired yet, so the bot check refuses every proof.

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::members::handle::skeleton;
use lilith_auth::rbac;
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_plugin_community::{AuditEvent, Comments, Community, Gate, ModPorts, Ports, Voter};
use lilith_plugin_content::tree::system_clock;
use lilith_plugin_content::Tree;
use lilith_sdk::Plugin;
use lilith_store::{Store, Ulid};

/// Plugin id (also its table prefix and permission namespace).
pub const ID: &str = "community";
/// Moderator permission (declared by the plugin manifest; admin + moderator, owner `*`).
pub const MOD_PERM: &str = "community.moderate";
/// Ancestors walked at most (a cycle or a runaway tree stops here).
const MAX_LINEAGE: usize = 64;

/// The vote [`Gate`] over lilithd's sessions and store (RBAC read live).
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct HostGate {
    sessions: Sessions,
    store: Store,
}

impl HostGate {
    pub fn new(sessions: Sessions, store: Store) -> Self {
        Self { sessions, store }
    }
}

impl Gate for HostGate {
    fn who(&self, head: &HeaderMap) -> Option<Voter> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        let csrf_ok = csrf.is_some_and(|c| ct_eq(c, &csrf_for(token)));
        Some(Voter {
            id: s.user.to_string(),
            csrf_ok,
        })
    }

    fn can(&self, member: &str, perm: &str) -> bool {
        allowed(&self.store, member, perm)
    }
}

/// Does `member` hold `perm` right now (RBAC read live)? Unknown or malformed = no.
fn allowed(store: &Store, member: &str, perm: &str) -> bool {
    let Ok(user) = member.parse::<Ulid>() else {
        return false;
    };
    store
        .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
        .unwrap_or(false)
}

/// W4-04d moderation ports: `community.moderate` read live, account age from `users`,
/// each action appended to the kernel audit chain (its own write, before the change).
pub fn mod_ports(store: &Store) -> ModPorts {
    let (ms, js, aus) = (store.clone(), store.clone(), store.clone());
    let q = "SELECT CAST((julianday(created_at) - 2440587.5) * 86400000 AS INTEGER)
             FROM users WHERE id = ?1 AND deleted_at IS NULL";
    ModPorts {
        can_moderate: Arc::new(move |m: &str| allowed(&ms, m, MOD_PERM)),
        joined_at: Arc::new(move |m: &str| {
            js.read(|c| c.opt::<(i64,)>(q, [m]))
                .ok()
                .flatten()
                .map(|(t,)| t)
        }),
        audit: Arc::new(move |ev: &AuditEvent<'_>| {
            aus.write(|c| crate::audit::append_on(c, ev.actor, ev.action, ev.target, ev.data))
                .map_err(|e| e.to_string())
        }),
    }
}

/// `node` and its ancestors, nearest first, through content's public tree API.
fn lineage(tree: &Tree, node: &str) -> Option<Vec<String>> {
    let mut out = vec![tree.get(node).ok()?];
    while let Some(p) = out.last().and_then(|n| n.parent.clone()) {
        if out.len() >= MAX_LINEAGE {
            return None;
        }
        out.push(tree.get(&p).ok()?);
    }
    Some(out.into_iter().map(|n| n.id).collect())
}

/// Live ports over `store`.
pub fn ports(store: &Store) -> Ports {
    let tree = Tree::new(store.clone(), system_clock());
    let (ms, rs) = (store.clone(), store.clone());
    Ports {
        clock: Arc::new(super::now_ms),
        lineage: Arc::new(move |n: &str| lineage(&tree, n)),
        is_member: Arc::new(move |id: &str| {
            let Ok(user) = id.parse::<Ulid>() else {
                return false;
            };
            matches!(ms.read(|c| Ok(rbac::role_of(c, user).is_ok())), Ok(true))
        }),
        resolve: Arc::new(move |h: &str| {
            let q = "SELECT user_id FROM member_profiles WHERE skeleton = ?1";
            let sk = skeleton(&h.to_ascii_lowercase());
            rs.read(|c| c.opt::<(String,)>(q, [&sk]))
                .ok()
                .flatten()
                .map(|(id,)| id)
        }),
        bot_check: Arc::new(|_: &str| false),
    }
}

/// The community plugin over `store` with moderation wired; its vote, flag and `mod/*`
/// routes behind [`HostGate`].
pub fn plugin(store: &Store, sessions: &Sessions) -> Arc<dyn Plugin> {
    let comments = Comments::new(store.clone(), ports(store)).with_moderation(mod_ports(store));
    let gate = HostGate::new(sessions.clone(), store.clone());
    Arc::new(Community::new(comments).with_gate(Arc::new(gate)))
}
