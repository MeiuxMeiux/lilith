//! The values handed to callers: an issued token and a resolved session.

use lilith_store::Ulid;

use super::STEP_UP_MS;

/// A freshly issued token. `Debug` never prints the token or CSRF value.
#[derive(Clone)]
pub struct Issued {
    pub id: Ulid,
    pub token: String,
    pub csrf: String,
    /// The full `Set-Cookie` value.
    pub cookie: String,
}

impl std::fmt::Debug for Issued {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Issued")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A live session resolved for one request. `Debug` never prints secrets.
#[derive(Clone)]
pub struct Session {
    pub id: Ulid,
    pub user: Ulid,
    /// Clock time when this request was resolved (step-up freshness is judged here).
    pub now_ms: i64,
    pub step_up_ms: Option<i64>,
    /// The CSRF token for the token presented with this request.
    pub(crate) presented_csrf: String,
    /// Set when this request rotated the token; the layer sends its cookie.
    pub rotated: Option<Issued>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("id", &self.id)
            .field("user", &self.user)
            .field("step_up_ms", &self.step_up_ms)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// Whether a step-up happened within the last [`STEP_UP_MS`].
    pub fn stepped_up(&self) -> bool {
        self.step_up_ms
            .is_some_and(|t| self.now_ms >= t && self.now_ms - t < STEP_UP_MS)
    }

    /// The CSRF token the page should use from now on.
    pub fn csrf(&self) -> String {
        match &self.rotated {
            Some(i) => i.csrf.clone(),
            None => self.presented_csrf.clone(),
        }
    }
}
