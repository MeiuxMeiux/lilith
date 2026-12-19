//! Media plugin wiring: the library over a store handle walled to `media_`, its
//! objects in `<data>/media` (content-addressed, shared class with ticket shots; a bucket
//! store plugs in through the same `Objects` handle once its keys are in the vault), and
//! the [`MediaHost`]: session cookie + `x-csrf-token`, perms read live from RBAC.
//! Routes mount at `/p/media/*` through the kernel gate: disabled = 404, rows kept.

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_kernel::config::Loaded;
use lilith_plugin_media::{Caller, Host, Library, Media};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::{PluginStore, Store, Ulid};

/// Media's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "media_";

/// Host services for the staff routes over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct MediaHost {
    sessions: Sessions,
    store: Store,
}

impl Host for MediaHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok: csrf.is_some_and(|c| ct_eq(c, &csrf_for(token))),
        })
    }

    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }

    /// `content:node:<id>` -> that page's title (its slug when untitled).
    fn owner_name(&self, owner: &str) -> String {
        let Some(id) = owner.strip_prefix(super::pages::media_uses::OWNER) else {
            return owner.to_owned();
        };
        let sql =
            "SELECT CASE title WHEN '' THEN slug ELSE title END FROM content_nodes WHERE id = ?1";
        let name: Option<(String,)> = self.store.read(|c| c.opt(sql, [id])).ok().flatten();
        name.map_or_else(|| owner.to_owned(), |n| n.0)
    }

    fn audit(&self, actor: &str, action: &str, target: &str) -> Result<(), String> {
        let row =
            |c: &lilith_store::Conn<'_>| crate::audit::append_on(c, actor, action, target, "{}");
        self.store.write(row).map_err(|e| e.to_string())
    }
}

/// The library over `store` and the local media dir (made if missing; nothing removed).
pub fn library(store: &Store, loaded: &Loaded) -> Result<Library, String> {
    let dir = loaded.data.media();
    std::fs::create_dir_all(&dir).map_err(|e| format!("media dir: {e}"))?;
    let objects = LocalStore::new(&dir).map_err(|e| e.to_string())?;
    // PREFIX is a valid constant identifier, so this cannot fail.
    let db = PluginStore::new(store.clone(), PREFIX).expect("media prefix");
    Ok(Library::new(db, Arc::new(objects), Arc::new(super::now_ms)))
}

/// The media plugin, every route wired (bare plugin on a wiring failure, so migrations
/// still run and the gate still answers).
pub fn plugin(store: &Store, sessions: &Sessions, loaded: &Loaded) -> Arc<dyn Plugin> {
    let host = MediaHost {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    match library(store, loaded) {
        Ok(lib) => Arc::new(Media::new(lib, Arc::new(host))),
        Err(e) => {
            tracing::error!(error = %e, "media wiring failed; routes stay bare");
            Arc::new(Media::default())
        }
    }
}
