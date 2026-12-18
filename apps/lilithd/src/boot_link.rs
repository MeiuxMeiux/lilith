//! Boot helpers: the passkey origin, the one-time A2-05 setup link, and the two entry points
//! (`boot` = the configured origin; `boot_local_dev` = DOGFOOD-10 explicit local sign-in).

use std::ffi::OsString;
use std::net::SocketAddr;

use lilith_auth::setup::Setup;
use lilith_auth::webauthn;
use lilith_kernel::config::Loaded;
use lilith_store::Store;
use url::Url;

use crate::audit::ChainHook;
use crate::boot::{boot_as, BootOptions, Booted};

/// Boot against `env` (the process environment in `main`, a clean one in tests).
/// The passkey origin is `https://<domain>`, or `http://localhost:<port>` with no domain.
pub fn boot<I>(o: &BootOptions, env: I) -> Result<Booted, String>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    boot_as(o, env, false)
}

/// Local dev mode refused: `listen` is not a loopback address (typed, never a fallback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotLoopback(pub String);

impl std::fmt::Display for NotLoopback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let l = &self.0;
        write!(
            f,
            "local dev mode needs a loopback listen (127.0.0.1 or ::1), not {l}"
        )
    }
}

impl NotLoopback {
    /// `Ok` only for an IP loopback socket address; `0.0.0.0`, `::`, names and LAN IPs refuse.
    pub fn check(listen: &str) -> Result<(), NotLoopback> {
        match listen.parse::<SocketAddr>() {
            Ok(a) if a.ip().is_loopback() => Ok(()),
            _ => Err(NotLoopback(listen.to_string())),
        }
    }
}

/// DOGFOOD-10: boot with the passkey rp id `localhost` and origin + setup link
/// `http://localhost:<port>`, ignoring the configured domain. Explicit only (a flag or
/// recipe), and refused unless `listen` is loopback, so the real domain is never served
/// from a public bind with a dev origin. Cookies are unchanged (`__Host-`, Secure): browsers
/// treat http://localhost as a secure context, the same path `just beta-up` uses.
pub fn boot_local_dev<I>(o: &BootOptions, env: I) -> Result<Booted, String>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    NotLoopback::check(&o.listen).map_err(|e| e.to_string())?;
    boot_as(o, env, true)
}

/// (rp id, origin) for this boot: `dev` or no domain = localhost on the listen port.
fn origin(l: &Loaded, listen: &str, dev: bool) -> (String, String) {
    match (&l.config.domain, dev) {
        (Some(d), false) => (d.clone(), format!("https://{d}")),
        _ => (
            "localhost".into(),
            format!("http://localhost:{}", port(listen)),
        ),
    }
}

pub(crate) fn passkey_config(
    loaded: &Loaded,
    listen: &str,
    dev: bool,
) -> Result<webauthn::Config, String> {
    let (rp_id, origin) = origin(loaded, listen, dev);
    let origin = Url::parse(&origin).map_err(|e| format!("origin: {e}"))?;
    Ok(webauthn::Config {
        rp_id,
        rp_name: loaded.config.name.clone(),
        origin,
    })
}

fn port(listen: &str) -> &str {
    listen.rsplit(':').next().unwrap_or("8787")
}

/// On an install with no finished owner, mint a fresh A2-05 link (earlier unused ones
/// are superseded). The token is only in the returned string: print it, never log it.
pub(crate) fn first_link(
    setup: &Setup,
    store: &Store,
    l: &Loaded,
    listen: &str,
    dev: bool,
) -> Result<Option<String>, String> {
    if !setup.needs_setup(store).map_err(|e| e.to_string())? {
        return Ok(None);
    }
    let m = setup
        .mint_setup(store, &ChainHook)
        .map_err(|e| e.to_string())?;
    let base = origin(l, listen, dev).1;
    Ok(Some(format!("{base}/admin/setup#{}", m.token)))
}
