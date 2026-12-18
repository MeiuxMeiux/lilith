//! Funnels host ports (F8-07): live sessions and RBAC, the vault seal (`seal:funnels`,
//! read at call time; ungranted = an error, never a fallback key) and the mail list's
//! double opt-in through mail's form path (the confirm mail is queued, never sent here).

use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_plugin_funnels::{MailList, Sealer, Session, ID};
use lilith_store::{Store, Ulid};

use super::Wiring;

/// Sessions and live RBAC over lilithd's store.
#[allow(missing_debug_implementations)] // service handles, never printed
pub struct Live {
    pub sessions: Sessions,
    pub store: Store,
}

impl Live {
    fn session(&self, head: &HeaderMap) -> Option<lilith_auth::session::Session> {
        let token = head
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
        self.sessions.resolve(&self.store, token).ok()
    }
}

impl Session for Live {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        self.session(head).map(|s| s.user.to_string())
    }
    /// A passkey step-up inside the last five minutes (lead export).
    fn stepped_up(&self, head: &HeaderMap) -> bool {
        self.session(head).is_some_and(|s| s.stepped_up())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
}

/// The vault's seal for plugin `funnels`, read at call time (ungranted = an error).
#[allow(missing_debug_implementations)]
pub struct Vault(pub Wiring);

impl Vault {
    fn with<T>(
        &self,
        f: impl FnOnce(&lilith_sdk::caps::Seal<'_>) -> Result<T, lilith_sdk::caps::CapError>,
    ) -> Result<T, String> {
        let (plugins, host) = self.0.get()?;
        let ctx = plugins.ctx(ID, host).map_err(|e| e.to_string())?;
        let seal = ctx.seal(ID).map_err(|e| e.to_string())?;
        f(&seal).map_err(|e| e.to_string())
    }
}

impl Sealer for Vault {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.seal(plain))
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.with(|s| s.open(sealed))
    }
    fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], String> {
        self.with(|s| s.mac(domain, data))
    }
}

/// Subscribe through the mail plugin's form path (double opt-in, confirm mail queued).
#[allow(missing_debug_implementations)]
#[cfg_attr(not(feature = "mail"), allow(dead_code))] // read only with mail compiled in
pub struct Lists {
    pub wiring: Wiring,
    pub from: String,
    pub base: String,
}

impl MailList for Lists {
    #[cfg(feature = "mail")]
    fn subscribe(&self, list: &str, email: &str, _consent: &str) -> Result<(), String> {
        use lilith_plugin_mail::lists::{Action, Call, Reply};
        let token = form_urlencoded::Serializer::new(String::new())
            .extend_pairs([("list", list), ("email", email)])
            .finish();
        let call = Call {
            action: Action::Subscribe,
            token,
            ip: None,
        };
        let mail = (self.from.as_str(), self.base.as_str());
        match super::mail::list_from(&self.wiring, call, mail, super::now_ms()) {
            Reply::Failed => Err("mail list runner failed".into()),
            _ => Ok(()),
        }
    }
    #[cfg(not(feature = "mail"))]
    fn subscribe(&self, _: &str, _: &str, _: &str) -> Result<(), String> {
        Err("mail is not compiled in".into())
    }
}
