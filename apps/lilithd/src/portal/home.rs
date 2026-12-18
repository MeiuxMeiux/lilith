//! The two handlers: the page (site chrome when the site is on, else a bare page that
//! points to the admin sign-in) and the JSON entries (session required, 401 otherwise).

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_auth::session::http::RequireSession;
use serde_json::json;

use super::Portal;
use crate::state::{internal, json};

const TITLE: &str = "Your account";
const WAIT: &str = "Loading what you can open here. Not signed in? Sign in at /admin.";

/// `GET /admin/api/account/portal`: the entries this user may open now.
pub(super) async fn api(State(p): State<Portal>, RequireSession(s): RequireSession) -> Response {
    match super::for_user(&p.st, s.user) {
        Ok(v) => json(StatusCode::OK, json!({ "entries": v })),
        Err(e) => internal(e),
    }
}

/// `GET /account`: the portal home page (the island fills it).
pub(super) async fn page(State(p): State<Portal>, req: Request) -> Response {
    #[cfg(feature = "content")]
    if let Some(site) = p.site.as_ref() {
        if p.st.plugins.is_enabled("content").unwrap_or(false) {
            use lilith_plugin_content::blocks::SkinBlock;
            let blocks = vec![
                SkinBlock::Heading {
                    level: 1,
                    text: TITLE.into(),
                },
                SkinBlock::Island {
                    name: "portal-home".into(),
                    text: WAIT.into(),
                },
            ];
            let look = site.look(&req);
            let worn = site.dressed((TITLE, "", blocks), &look, super::PATH);
            return worn.unwrap_or_else(internal);
        }
    }
    let _ = (&p, &req);
    bare()
}

/// No site: a plain page (no script, no style) that points to the sign-in.
fn bare() -> Response {
    let h = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{TITLE}</title>\
         </head><body><main><h1>{TITLE}</h1><p><a href=\"/admin\">Sign in</a></p></main></body></html>"
    );
    let ct = [(header::CONTENT_TYPE, "text/html; charset=utf-8")];
    (StatusCode::OK, ct, h).into_response()
}
