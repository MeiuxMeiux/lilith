//! Pack endpoints (W1-10b) over the kernel `packs::Installer` (P4-05):
//! - GET    /admin/api/packs       -> `{packs:[row]}` (active installs only)
//! - POST   /admin/api/packs       zip body -> 200 `{installed: row}` or `{rejected:
//!   {reason,detail,signer}}`; plugins.manage + step-up + CSRF; 503 past `crate::heavy`
//! - DELETE /admin/api/packs/{id}  -> `{restored: row|null}`; unknown id = 404
//!
//! Rows never carry the on-disk dir, files are never deleted, each change audits.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_kernel::packs::{self, Installed, Installer, Reject, Uninstalled};
use lilith_store::Conn;
use serde_json::{json, Value};

use crate::perms::role_with;
use crate::plugins::PERM;
use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/admin/api/packs",
            get(list)
                .post(upload)
                .layer(DefaultBodyLimit::max(packs::MAX_ARCHIVE)),
        )
        .route("/admin/api/packs/{id}", delete(remove))
}

/// The boot installer: `<data>/packs`, no trusted keys yet (GUI later), unsigned allowed.
pub fn installer(data_root: &std::path::Path) -> Result<Installer, String> {
    let fonts = include_str!("../../../ui/kit/fonts/fonts.toml");
    Ok(Installer {
        root: data_root.join("packs"),
        trusted: Vec::new(),
        require_trusted: false,
        fonts: lilith_skin::FontCatalog::from_toml(fonts).map_err(|e| e.to_string())?,
    })
}

fn row(r: &Installed) -> Value {
    json!({
        "id": r.id, "version": r.version, "kind": r.kind, "name": r.name,
        "digest": r.digest, "signer": r.signer, "trusted": r.trusted, "state": r.state,
    })
}

/// One audit row per committed install/uninstall: id, version, digest, signer; no file bytes.
fn chain(c: &Conn<'_>, actor: &str, action: &str, r: &Installed) -> lilith_store::Result<()> {
    let data = json!({ "version": r.version, "digest": r.digest, "signer": r.signer });
    crate::audit::append_on(c, actor, action, &r.id, &data.to_string())
}

/// The snake-case code the admin panel keys its messages on (ui/admin/plugins REASONS).
pub fn reason(r: &Reject) -> &'static str {
    match r {
        Reject::Zip(_) => "zip",
        Reject::Traversal(_) => "traversal",
        Reject::Symlink(_) => "symlink",
        Reject::Duplicate(_) => "duplicate",
        Reject::FileTooLarge(_) => "file_too_large",
        Reject::TotalTooLarge => "total_too_large",
        Reject::TooManyFiles => "too_many_files",
        Reject::Ratio(_) => "ratio",
        Reject::Script { .. } => "script",
        Reject::EventHandler(_) => "event_handler",
        Reject::ScriptUrl(_) => "script_url",
        Reject::Svg { .. } => "svg",
        Reject::UnknownType(_) => "unknown_type",
        Reject::Layout(_) => "layout",
        Reject::Manifest(_) => "manifest",
        Reject::Signature(_) => "signature",
        Reject::Untrusted => "untrusted",
        Reject::Skin(_) => "skin",
        Reject::NotInstalled(_) => "not_installed",
        Reject::Io(_) => "io",
        Reject::Store(_) => "store",
    }
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match packs::list(&st.store) {
        Ok(mut all) => {
            all.retain(|r| r.state == "active");
            let on: Vec<Value> = all.iter().map(row).collect();
            json(StatusCode::OK, json!({ "packs": on }))
        }
        Err(e) => internal(e),
    }
}

async fn upload(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    body: Bytes,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    if !s.stepped_up() {
        return Refusal::StepUp.into_response();
    }
    let actor = s.user.to_string();
    crate::heavy::respond(st.heavy.clone(), move || install(&st, &actor, &body)).await
}

fn install(st: &AppState, actor: &str, zip: &[u8]) -> Response {
    let hook = |c: &Conn<'_>, r: &Installed| chain(c, actor, "pack.install", r);
    let body = match st.packs.install_with(&st.store, zip, &hook) {
        Ok(r) => json!({ "installed": row(&r) }),
        Err(e @ (Reject::Io(_) | Reject::Store(_))) => {
            tracing::error!(error = %e, "pack install failed");
            json!({ "rejected": { "reason": reason(&e), "detail": "", "signer": null } })
        }
        Err(e) => {
            json!({ "rejected": { "reason": reason(&e), "detail": e.to_string(), "signer": null } })
        }
    };
    json(StatusCode::OK, body)
}

async fn remove(
    State(st): State<AppState>,
    Path(id): Path<String>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let actor = s.user.to_string();
    let hook = |c: &Conn<'_>, u: &Uninstalled| chain(c, &actor, "pack.uninstall", &u.removed);
    match st.packs.uninstall_with(&st.store, &id, &hook) {
        Ok(u) => json(
            StatusCode::OK,
            json!({ "restored": u.restored.as_ref().map(row) }),
        ),
        Err(Reject::NotInstalled(_)) => err(StatusCode::NOT_FOUND, "not_installed"),
        Err(e) => internal(e),
    }
}
