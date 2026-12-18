//! W4-10 admin search over the lilith-search registry (the palette hook is W4-10b):
//! - GET  /admin/api/search?q=&kinds=a,b: signed in; each kind needs its live perm
//!   ([`KINDS`]) and its plugin enabled; none left = 403. `q` <= 200 chars (else 422),
//!   sanitised to quoted FTS5 terms by `lilith_search::Expr`; at most 50 merged hits.
//!   Hidden, held, shadowed and deleted comments never appear, whoever asks.
//! - POST /admin/api/search/rebuild: `settings.edit` (admin, owner) + CSRF; every enabled
//!   kind fills a NEW table and switches to it (old kept); one audit row.

use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_search::{Rebuilt, Search, LIMIT, MAX_QUERY};
use lilith_store::Ulid;
use serde_json::json;

use crate::perms::{allowed, role_with};
use crate::state::{err, internal, json, AppState};

/// Searchable kind -> (owning plugin, live permission).
pub const KINDS: [(&str, &str, &str); 2] = [
    ("content", "content", "content.view"),
    ("comments", "community", "community.moderate"),
];
/// Permission for a rebuild.
pub const REBUILD_PERM: &str = "settings.edit";

#[derive(Clone)]
struct St {
    app: AppState,
    search: Search,
}

/// The registry over `app`'s store: every compiled-in searchable kind.
#[allow(unused_mut, unused_variables)]
pub fn registry(app: &AppState) -> Search {
    let mut s = Search::new();
    #[cfg(feature = "content")]
    {
        use lilith_plugin_content::discover::{searchable::ContentSearch, Base, Cfg, Discover};
        use lilith_plugin_content::tree::system_clock;
        if let Ok(base) = Base::parse(&app.origin.to_ascii_lowercase()) {
            let cfg = Cfg::new(base, &app.product);
            let d = Discover::new(app.store.clone(), system_clock(), cfg);
            s = s.with(std::sync::Arc::new(ContentSearch(d)));
        }
    }
    #[cfg(feature = "community")]
    {
        use lilith_plugin_community::{search::CommentSearch, Comments};
        let c = Comments::new(app.store.clone(), super::community::ports(&app.store));
        s = s.with(std::sync::Arc::new(CommentSearch(c)));
    }
    s
}

/// The routes (merged under the session layer).
pub fn routes(app: AppState) -> Router {
    let search = registry(&app);
    Router::new()
        .route("/admin/api/search", get(query))
        .route("/admin/api/search/rebuild", post(rebuild))
        .with_state(St { app, search })
}

/// Registered kinds whose plugin is enabled and, given `user`, whose perm they hold now.
fn usable(st: &St, user: Option<Ulid>) -> Result<Vec<&'static str>, String> {
    let (app, mut out) = (&st.app, Vec::new());
    for (kind, plugin, perm) in KINDS {
        if !st.search.kinds().contains(&kind) {
            continue;
        }
        let on = app.plugins.is_enabled(plugin).map_err(|e| e.to_string())?;
        let may = |u| app.store.read(|c| Ok(allowed(c, u, perm).unwrap_or(false)));
        if on && user.map_or(Ok(true), may).map_err(|e| e.to_string())? {
            out.push(kind);
        }
    }
    Ok(out)
}

async fn query(State(st): State<St>, RequireSession(s): RequireSession, uri: Uri) -> Response {
    let pairs = form_urlencoded::parse(uri.query().unwrap_or("").as_bytes());
    let (mut q, mut want) = (String::new(), None::<String>);
    for (k, v) in pairs {
        match k.as_ref() {
            "q" => q = v.into_owned(),
            "kinds" => want = Some(v.into_owned()),
            _ => {}
        }
    }
    if q.chars().count() > MAX_QUERY {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "query_too_long");
    }
    let mut kinds = match usable(&st, Some(s.user)) {
        Ok(k) => k,
        Err(e) => return internal(e),
    };
    if let Some(w) = want {
        kinds.retain(|k| w.split(',').any(|x| x.trim() == *k));
    }
    if kinds.is_empty() {
        return err(StatusCode::FORBIDDEN, "forbidden");
    }
    match st.search.query(&q, &kinds, LIMIT) {
        Ok(hits) => json(StatusCode::OK, json!({ "kinds": kinds, "hits": hits })),
        Err(e) => internal(e),
    }
}

async fn rebuild(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    if let Err(r) = role_with(&st.app, s.user, REBUILD_PERM) {
        return *r;
    }
    let kinds = match usable(&st, None) {
        Ok(k) => k,
        Err(e) => return internal(e),
    };
    let mut done: Vec<Rebuilt> = Vec::new();
    let res = st.search.rebuild(&kinds, &mut done);
    let data = json!({ "rebuilt": done, "ok": res.is_ok() }).to_string();
    let u = s.user.to_string();
    let audited = st
        .app
        .store
        .write(|c| crate::audit::append_on(c, &u, "search.rebuild", "search", &data));
    if let Err(e) = res {
        return internal(e);
    }
    match audited {
        Ok(_) => json(StatusCode::OK, json!({ "rebuilt": done })),
        Err(e) => internal(e),
    }
}
