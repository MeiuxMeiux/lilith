//! Staff previews: `GET /items/{id}/preview/{variant}` (media.upload) serves a variant of
//! any live item, published or not, so the library can show what was uploaded before a
//! page uses it. `private, no-store` and the public sandbox CSP. `variant` is a stored
//! name (`390.webp`) or `small` (grid tile) / `large` (crop preview); items with no sized
//! variants (SVG, small rasters) answer both with the original. The public route is
//! untouched: a draft item still answers 404 there.

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap};
use axum::response::{IntoResponse, Response};
use lilith_storage::ObjectKey;
use lilith_store::params;

use crate::routes::{blocking, fail, gate, St, CSP};
use crate::{Error, Library, Result, Variant, UPLOAD_PERM};

/// Staff bytes are never cached by a browser or a proxy.
pub const PRIVATE: &str = "private, no-store";

impl Library {
    /// The stored variant name `want` resolves to for item `id`.
    fn pick(&self, id: &str, want: &str) -> Result<String> {
        let vs = self.variants(id)?;
        let sized = |v: &&Variant| !v.name.starts_with("orig.");
        let hit = match want {
            "small" => vs.iter().filter(sized).min_by_key(|v| (v.width, v.bytes)),
            "large" => vs.iter().filter(sized).max_by_key(|v| (v.width, -v.bytes)),
            n => vs.iter().find(|v| v.name == n),
        };
        let hit = match want {
            "small" | "large" => hit.or_else(|| vs.first()),
            _ => hit,
        };
        hit.map(|v| v.name.clone()).ok_or(Error::NotFound)
    }

    /// `(mime, bytes)` of a live item's variant for staff, published or not;
    /// [`Error::NotFound`] when the item is unknown or retired or the variant unknown.
    /// Blocking (object get).
    pub fn preview(&self, id: &str, want: &str) -> Result<(String, Vec<u8>)> {
        self.get(id)?;
        let name = self.pick(id, want)?;
        let sql = "SELECT mime, object_key FROM media_variants WHERE item_id = ?1 AND name = ?2";
        let row: Option<(String, String)> = self.db.read(|c| c.opt(sql, params![id, name]))?;
        let (mime, key) = row.ok_or(Error::NotFound)?;
        Ok((mime, self.objects.get(&ObjectKey::parse(&key)?)?))
    }
}

pub(crate) async fn serve(
    State(s): State<St>,
    head: HeaderMap,
    Path((id, v)): Path<(String, String)>,
) -> Response {
    if let Err(r) = gate(&s, &head, UPLOAD_PERM, false) {
        return r.into_response();
    }
    let lib = s.lib.clone();
    match blocking(move || lib.preview(&id, &v)).await {
        Ok((mime, bytes)) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, PRIVATE.into()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
                (header::CONTENT_SECURITY_POLICY, CSP.into()),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => fail(&e),
    }
}
