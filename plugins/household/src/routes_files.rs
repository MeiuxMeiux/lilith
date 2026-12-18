//! Profile file routes (`household.view`): upload (multipart `kind` + `file`), open (logs
//! the open, returns a 60 s keyed link) and the link itself, which still needs a staff
//! session and logs every read. Bytes go out no-store, nosniff, sandboxed.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::files_read::mime;
use crate::model::MAX_PHOTO;
use crate::multipart::parts;
use crate::routes::{fail, gate, out, St, VIEW};
use crate::routes_admin::stamp;
use crate::routes_profile::{pfail, subject, P};

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route(
            &format!("{P}/files"),
            post(upload).layer(DefaultBodyLimit::max(MAX_PHOTO + 64 * 1024)),
        )
        .route(&format!("{P}/files/{{fid}}/open"), post(open))
        .route("/api/admin/files/{fid}/raw", get(raw))
}

async fn upload(
    State(st): State<St>,
    head: HeaderMap,
    Path((k, id)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    out((|| {
        let (who, s) = subject(&st, &head, &k, &id)?;
        let ct = head
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let ps = parts(ct, &body);
        let kind = ps
            .iter()
            .find(|p| p.0 == "kind")
            .map(|p| String::from_utf8_lossy(p.2).trim().to_string());
        let file = ps.iter().find(|p| p.0 == "file");
        let (Some(kind), Some(file)) = (kind, file) else {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, "invalid"));
        };
        let f =
            st.0.add_file(&who, &s, &kind, &file.1, file.2)
                .map_err(pfail)?;
        Ok(
            json!({ "id": f.id, "name": f.name, "kind": f.kind, "size": f.size,
                   "at": stamp(f.at), "by": st.1.name(&f.by).unwrap_or(f.by) }),
        )
    })())
}

async fn open(
    State(st): State<St>,
    head: HeaderMap,
    Path((k, id, fid)): Path<(String, String, String)>,
) -> Response {
    out((|| {
        let (who, s) = subject(&st, &head, &k, &id)?;
        let (exp, sig, at) = st.0.open_file(&who, &s, &fid).map_err(fail)?;
        let url = format!("/p/household/api/admin/files/{fid}/raw?exp={exp}&sig={sig}");
        Ok(json!({ "url": url, "logged_at": stamp(at) }))
    })())
}

#[derive(Deserialize)]
struct Link {
    #[serde(default)]
    exp: i64,
    #[serde(default)]
    sig: String,
}

async fn raw(
    State(st): State<St>,
    head: HeaderMap,
    Path(fid): Path<String>,
    Query(q): Query<Link>,
) -> Response {
    let got = gate(&st, &head, VIEW)
        .and_then(|who| st.0.read_file(&who, &fid, q.exp, &q.sig).map_err(fail));
    match got {
        Ok(b) => {
            let m = mime(&b);
            let disp = if m == "application/pdf" {
                "attachment"
            } else {
                "inline"
            };
            let hs = [
                (header::CONTENT_TYPE, m),
                (header::CACHE_CONTROL, "no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (
                    header::CONTENT_SECURITY_POLICY,
                    "sandbox; default-src 'none'",
                ),
                (header::CONTENT_DISPOSITION, disp),
            ];
            (hs, b).into_response()
        }
        Err(e) => out(Err(e)),
    }
}
