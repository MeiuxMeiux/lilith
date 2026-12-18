//! Test users: an owner, an editor, and step-up, without a passkey ceremony.

use lilith_auth::rbac;
use lilith_auth::session::{Issued, COOKIE};
use lilith_auth::webauthn::SignIn;
use lilith_store::Ulid;
use lilithd::audit::ChainHook;

use super::Rig;

/// A signed-in user and the cookie/CSRF pair the browser would hold.
pub struct Who {
    pub user: Ulid,
    pub issued: Issued,
}

impl Who {
    pub fn cookie(&self) -> String {
        format!("{COOKIE}={}", self.issued.token)
    }
}

impl Rig {
    /// Create the first owner (no passkey ceremony: the session API takes the result).
    pub fn owner(&self) -> Who {
        let st = &self.booted.state;
        let user = rbac::in_tx(&st.store, |c| {
            rbac::create_first_owner(c, &ChainHook, "Nocturne Owner")
        })
        .unwrap();
        self.sign_in(user)
    }

    pub fn editor(&self, owner: &Who) -> Who {
        let st = &self.booted.state;
        let user = rbac::in_tx(&st.store, |c| {
            rbac::create_user(c, &ChainHook, owner.user, "Nocturne Editor", "editor")
        })
        .unwrap();
        self.sign_in(user)
    }

    /// Sign `user` in (no passkey ceremony), for fixtures that create their own users.
    pub fn who(&self, user: Ulid) -> Who {
        self.sign_in(user)
    }

    fn sign_in(&self, user: Ulid) -> Who {
        let st = &self.booted.state;
        let issued = st
            .sessions
            .sign_in(
                &st.store,
                SignIn {
                    user,
                    passkey: Ulid::new(),
                },
                "test",
                None,
            )
            .unwrap();
        Who { user, issued }
    }

    /// Record a fresh step-up on `w`'s session (rotates the token).
    pub fn step_up(&self, w: &Who) -> Who {
        let st = &self.booted.state;
        let who = SignIn {
            user: w.user,
            passkey: Ulid::new(),
        };
        let issued = st
            .sessions
            .step_up(&st.store, &w.issued.token, who)
            .unwrap();
        Who {
            user: w.user,
            issued,
        }
    }
}
