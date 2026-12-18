//! W4-05 IndexNow. The key is public by protocol (the endpoint fetches `/{key}.txt` and
//! compares), so it is a plain `site` setting ([`KEY`]), never a vault secret: 32 random
//! hex made on first need, rotated by the owner ([`rotate_key`]). Pings are OFF unless
//! the owner sets `site.indexnow = true`; they go only through lilith-egress under
//! [`CAP`] (free, one allowlisted host). Tests replay a recorded fixture.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lilith_egress::{Capability, Egress, Method, Registry, Request};
use lilith_store::{Conn, Store, Ulid};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::security::{save, site_settings};
use super::seo::reply;
use super::Site;

pub const CAP: &str = "seo:indexnow";
pub const HOST: &str = "api.indexnow.org";
pub const ENDPOINT: &str = "https://api.indexnow.org/indexnow";
/// `site` setting keys: the on switch and the public key.
pub const ON: &str = "indexnow";
pub const KEY: &str = "indexnow_key";
const SYSTEM: &str = "system:indexnow";
/// Most URLs in one ping (protocol limit).
pub const MAX_URLS: usize = 10_000;

/// The egress capability: free, one host, small answers.
pub fn capability() -> Capability {
    Capability::new(CAP, &[HOST]).max_bytes(16 * 1024)
}

/// A registry holding only [`capability`].
pub fn registry() -> Registry {
    Registry::new().with(capability())
}

/// A protocol-valid key: 8-128 of `a-z A-Z 0-9 -`.
pub fn key_ok(k: &str) -> bool {
    (8..=128).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The saved key, if valid.
pub fn key(c: &Conn<'_>) -> lilith_store::Result<Option<String>> {
    let v = site_settings(c)?;
    Ok(v.get(KEY)
        .and_then(Value::as_str)
        .filter(|k| key_ok(k))
        .map(str::to_string))
}

/// A fresh key: 32 hex, sha256 of two ULIDs (160 OS-random bits).
pub(super) fn fresh() -> String {
    let mut h = Sha256::new();
    h.update(format!("{}{}", Ulid::new(), Ulid::new()));
    h.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A fresh key saved by `by` as a NEW `site` settings revision (other keys kept).
pub fn rotate_on(c: &Conn<'_>, by: &str) -> lilith_store::Result<String> {
    let k = fresh();
    let mut v = site_settings(c)?;
    if !v.is_object() {
        v = json!({});
    }
    v[KEY] = json!(k);
    save(c, &v, by)?;
    Ok(k)
}

/// The key, generated and saved if unset.
pub fn ensure_key(store: &Store) -> lilith_store::Result<String> {
    store.write(|c| match key(c)? {
        Some(k) => Ok(k),
        None => rotate_on(c, SYSTEM),
    })
}

/// A new key (owner action); the old key file stops answering at once.
pub fn rotate_key(store: &Store) -> lilith_store::Result<String> {
    store.write(|c| rotate_on(c, SYSTEM))
}

/// What a ping did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ping {
    /// Switched off: nothing was sent.
    Off,
    /// No URL on this site to report: nothing was sent.
    Nothing,
    /// Sent; the endpoint's status.
    Sent(u16),
}

/// Report `urls` (absolute, on `base` only; others dropped) to IndexNow.
pub async fn ping(
    store: &Store,
    egress: &Egress,
    base: &str,
    urls: &[String],
) -> Result<Ping, String> {
    let on = store.read(|c| Ok(site_settings(c)?.get(ON) == Some(&json!(true))));
    if !on.map_err(|e| e.to_string())? {
        return Ok(Ping::Off);
    }
    let prefix = format!("{}/", base.trim_end_matches('/'));
    let ours = |u: &&String| u.starts_with(&prefix) || **u == base;
    let list: Vec<&String> = urls.iter().filter(ours).take(MAX_URLS).collect();
    if list.is_empty() {
        return Ok(Ping::Nothing);
    }
    let key = ensure_key(store).map_err(|e| e.to_string())?;
    let host = base
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    let body = json!({"host": host, "key": key, "urlList": list});
    let req = Request::get(CAP, ENDPOINT)
        .header("content-type", "application/json; charset=utf-8")
        .body(Method::POST, body.to_string().into_bytes());
    let res = egress.send(req).await.map_err(|e| e.to_string())?;
    Ok(Ping::Sent(res.status))
}

impl Site {
    /// `/{key}.txt` answers the key; `None` for any other path (the site handles it).
    pub(super) fn key_file(&self, path: &str) -> Option<Response> {
        let name = path.strip_prefix('/')?.strip_suffix(".txt")?;
        if !key_ok(name) {
            return None;
        }
        match self.store.read(key) {
            Ok(Some(k)) if k == name => Some(reply("text/plain; charset=utf-8", k)),
            Ok(_) => None,
            Err(_) => Some(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        }
    }

    /// Ping over the site's own base (publishes ping through `publish::IndexQueue`).
    pub async fn index_now(&self, egress: &Egress, urls: &[String]) -> Result<Ping, String> {
        ping(&self.store, egress, &self.origin, urls).await
    }
}
