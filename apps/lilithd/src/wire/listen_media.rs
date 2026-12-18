//! W6-06b: one audio file from `<data>/media/audio`, whole or one byte range, so the
//! player can seek (split from listen_files.rs at its line cap).

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use super::listen_files::audio_type;

/// The largest byte range one response carries (the player asks for the rest).
const CHUNK: u64 = 4 << 20;

/// `bytes=a-b` / `bytes=a-` / `bytes=-n` against `len`: the inclusive range, or `None`.
pub fn range(h: &str, len: u64) -> Option<(u64, u64)> {
    let spec = h.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let (start, end) = match (a.trim(), b.trim()) {
        ("", n) => (
            len.checked_sub(n.parse::<u64>().ok()?.min(len))?,
            len.checked_sub(1)?,
        ),
        (a, "") => (a.parse().ok()?, len.checked_sub(1)?),
        (a, b) => (
            a.parse().ok()?,
            b.parse::<u64>().ok()?.min(len.checked_sub(1)?),
        ),
    };
    (start <= end && end < len).then_some((start, end))
}

/// One audio file, whole or one byte range (206); 404 when missing, 416 on a bad range.
pub fn audio(dir: PathBuf, name: &str, head: &HeaderMap) -> Response {
    let Some(ct) = audio_type(name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(mut f) = std::fs::File::open(dir.join(name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let want = head.get(header::RANGE).and_then(|v| v.to_str().ok());
    let (code, (start, end)) = match want.map(|w| range(w, len)) {
        None if len > 0 => (StatusCode::OK, (0, len - 1)),
        None => return ([(header::CONTENT_TYPE, ct)], Vec::new()).into_response(),
        Some(Some((a, b))) => (StatusCode::PARTIAL_CONTENT, (a, b.min(a + CHUNK - 1))),
        Some(None) => {
            let cr = format!("bytes */{len}");
            return (
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, cr)],
            )
                .into_response();
        }
    };
    let mut buf = vec![0; (end - start + 1) as usize];
    if f.seek(SeekFrom::Start(start))
        .and_then(|_| f.read_exact(&mut buf))
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let cr = format!("bytes {start}-{end}/{len}");
    let h = [
        (header::CONTENT_TYPE, ct.to_string()),
        (header::ACCEPT_RANGES, "bytes".to_string()),
        (header::CACHE_CONTROL, "private, no-cache".to_string()),
        (header::CONTENT_RANGE, cr),
    ];
    let mut res = (code, h, buf).into_response();
    if code == StatusCode::OK {
        res.headers_mut().remove(header::CONTENT_RANGE);
    }
    res
}
