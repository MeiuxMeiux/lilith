//! W7-04a shared: state, router, the live gate, node JSON, Tree errors, audit.

use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::Router;
use lilith_plugin_content::{
    tree::system_clock, Error as TreeErr, Node, RevError, Revisions, Tree,
};
use lilith_store::Ulid;
use serde_json::{json, Value};

use crate::audit::append_on;
use crate::perms::role_with;
use crate::state::{err, internal, json, AppState};

#[path = "pages_blocks.rs"]
mod blocks;
#[path = "pages_post.rs"]
mod post;
#[path = "pages_status.rs"]
mod status;
#[path = "pages_view.rs"]
mod view;
#[path = "pages_write.rs"]
mod write;

/// The site handle the preview renders through (`None` = site off: preview 404).
pub type SiteRef = Option<Arc<crate::site::Site>>;

#[derive(Clone)]
struct St {
    app: AppState,
    tree: Tree,
    revs: Revisions,
    site: SiteRef,
    /// Serialises the base_rev check with the save (one process owns the store).
    save: Arc<Mutex<()>>,
}

/// The routes (merged under the session layer); the Tree carries the IndexNow observer.
pub fn routes(b: &crate::Booted, site: SiteRef) -> Router {
    let app = b.state.clone();
    let tree = crate::wire::content::tree(&app.store, &b.index);
    let revs = Revisions::new(app.store.clone(), system_clock());
    let save = Arc::new(Mutex::new(()));
    let st = St {
        app,
        tree,
        revs,
        site,
        save,
    };
    let one = "/admin/api/pages/{id}";
    Router::new()
        .route("/admin/api/pages", get(view::list).post(write::create))
        .route(one, get(view::one))
        .route(&format!("{one}/blocks"), put(write::blocks))
        .route(&format!("{one}/meta"), put(status::meta))
        .route(&format!("{one}/status"), post(status::status))
        .route(&format!("{one}/history"), get(view::history))
        .route(&format!("{one}/restore"), post(write::restore))
        .route(&format!("{one}/preview"), get(view::preview))
        .with_state(st.clone())
        .merge(post::routes(b, st))
}

/// `Ok` when content is on and `user` holds `perm` right now; else the response to send.
fn gate(st: &St, user: Ulid, perm: &str) -> Result<(), Box<Response>> {
    if !st.app.plugins.is_enabled("content").unwrap_or(false) {
        return Err(Box::new(err(StatusCode::NOT_FOUND, "content_off")));
    }
    role_with(&st.app, user, perm).map(|_| ())
}

/// One node as JSON.
fn node(n: &Node) -> Value {
    json!({
        "id": n.id, "parent": n.parent.clone().unwrap_or_default(), "kind": n.kind.as_str(),
        "slug": n.slug, "title": n.title, "position": n.position, "status": n.status.as_str(),
        "publish_at": n.publish_at, "published_at": n.published_at,
    })
}

/// A Tree refusal as its HTTP answer.
fn tree_err(e: TreeErr) -> Response {
    match e {
        TreeErr::NotFound(_) => err(StatusCode::NOT_FOUND, "unknown_page"),
        TreeErr::SlugTaken { .. } => err(StatusCode::CONFLICT, "slug_taken"),
        TreeErr::BadSlug(_) => err(StatusCode::UNPROCESSABLE_ENTITY, "bad_slug"),
        TreeErr::Cycle { .. } => err(StatusCode::CONFLICT, "cycle"),
        TreeErr::Unfilled(_) => err(StatusCode::CONFLICT, "unfilled"),
        TreeErr::Transition { from, to } => json(
            StatusCode::CONFLICT,
            json!({ "error": "bad_transition", "from": from.as_str(), "to": to.as_str() }),
        ),
        e => internal(e),
    }
}

/// Append `page.<what>` for `id` with `{detail}`; `Err` = the 500 to send.
fn audit(st: &St, user: Ulid, what: &str, id: &str, detail: Value) -> Result<(), Box<Response>> {
    let (u, action) = (user.to_string(), format!("page.{what}"));
    let data = json!({ "detail": detail }).to_string();
    st.app
        .store
        .write(|c| append_on(c, &u, &action, id, &data))
        .map_err(|e| Box::new(internal(e)))
}

/// A title is 1-200 characters, not blank.
fn title_ok(t: &str) -> bool {
    !t.trim().is_empty() && t.chars().count() <= 200
}

/// Audit a new revision and answer `{rev, restored_from}`.
fn respond_rev(
    st: &St,
    user: lilith_store::Ulid,
    what: &str,
    id: &str,
    saved: Result<lilith_plugin_content::Revision, RevError>,
) -> Response {
    let r = match saved {
        Ok(r) => r,
        Err(RevError::NotFound { .. }) => return err(StatusCode::NOT_FOUND, "unknown_rev"),
        Err(RevError::NodeNotFound(_)) => return err(StatusCode::NOT_FOUND, "unknown_page"),
        Err(e) => return internal(e),
    };
    let detail = json!({ "id": id, "rev": r.rev, "restored_from": r.restored_from });
    match audit(st, user, what, id, detail) {
        Ok(()) => json(
            StatusCode::OK,
            json!({ "rev": r.rev, "restored_from": r.restored_from }),
        ),
        Err(resp) => *resp,
    }
}
