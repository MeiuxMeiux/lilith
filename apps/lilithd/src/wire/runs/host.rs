//! The runs host port over lilithd: the session cookie, live RBAC, guardianship (with feature
//! `household`) and the session's passkey step-up (publishing the cancel policy, A1-08).

use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Session, Sessions};
use lilith_plugin_runs::Host;
use lilith_store::{Store, Ulid};

/// Sessions, live RBAC and guardianship over lilithd's store.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub(super) struct Live {
    pub(super) sessions: Sessions,
    pub(super) store: Store,
}

/// The session behind the request's cookie, if live.
fn session(l: &Live, head: &HeaderMap) -> Option<Session> {
    let token = head
        .get_all(header::COOKIE)
        .iter()
        .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
    l.sessions.resolve(&l.store, token).ok()
}

impl Host for Live {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        session(self, head).map(|s| s.user.to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
    fn owns(&self, guardian: &str, dependent: &str) -> bool {
        #[cfg(feature = "household")]
        if crate::wire::household::owns(&self.store, guardian, dependent) {
            return true;
        }
        guardian == dependent
    }
    fn stepped_up(&self, head: &HeaderMap) -> bool {
        session(self, head).is_some_and(|s| s.stepped_up())
    }
}
