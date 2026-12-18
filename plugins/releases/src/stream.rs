//! R2: `/dl` streams the stored file in 64 KiB chunks (never buffered whole); the
//! download slot (`permit`) is held until the body ends or the client goes away.

use axum::body::{Body, Bytes};
use tokio::io::AsyncReadExt;
use tokio::sync::OwnedSemaphorePermit;

const CHUNK: usize = 64 * 1024;

/// A response body reading `file` to its end while holding `permit`.
pub fn body(file: std::fs::File, permit: OwnedSemaphorePermit) -> Body {
    let f = tokio::fs::File::from_std(file);
    let s = futures_util::stream::unfold(Some((f, permit)), |st| async move {
        let (mut f, p) = st?;
        let mut buf = vec![0u8; CHUNK];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(Bytes::from(buf)), Some((f, p))))
            }
            Err(e) => Some((Err(e), None)),
        }
    });
    Body::from_stream(s)
}

/// `code` with `Retry-After: secs` (at least 1) and `no-store`.
pub(crate) fn retry(code: axum::http::StatusCode, secs: u64) -> axum::response::Response {
    use axum::{http::header, response::IntoResponse};
    let h = [
        (header::RETRY_AFTER, secs.max(1).to_string()),
        (header::CACHE_CONTROL, "no-store".into()),
    ];
    (code, h).into_response()
}
