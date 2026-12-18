//! The stored signed copy as `application/pdf`, for its signer or `waivers.manage`.

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::routes::{fail, gate, out, St, MANAGE};

/// The stored signed copy, for its signer or `waivers.manage`.
pub(crate) async fn pdf(State(st): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    let r = (|| {
        let who = gate(&st, &head, None)?;
        let (signer, _, _) = st.0.signature(&id).map_err(fail)?;
        if signer != who && !st.1.can(&who, MANAGE) {
            return Err((StatusCode::FORBIDDEN, "forbidden"));
        }
        st.0.pdf(&id).map_err(fail)
    })();
    match r {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/pdf"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => out(Err(e)),
    }
}
