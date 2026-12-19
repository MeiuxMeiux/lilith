//! `POST /target` `{folder}` (owner + step-up): point runs at a local folder, or back to
//! the bucket with `{folder: null}`. A refused folder answers 400 with the reason; the
//! change is one append-only row plus one audit event in the same transaction.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

use super::gate::{json as reply, refuse};
use super::{BackupsWeb, TARGET_ACTION};
use crate::target::{self, Target};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TargetIn {
    folder: Option<String>,
}

pub(crate) async fn target(State(w): State<BackupsWeb>, head: HeaderMap, body: Bytes) -> Response {
    let user = match w.owner(&head, true) {
        Ok(u) => u.to_string(),
        Err(r) => return *r,
    };
    let Ok(t) = serde_json::from_slice::<TargetIn>(&body) else {
        return refuse(StatusCode::BAD_REQUEST, "target_json");
    };
    let t = match t.folder.as_deref().map(str::trim) {
        None | Some("") => Target::Bucket,
        Some(f) => match target::folder(f, &w.paths.db) {
            Ok(t) => t,
            Err(crate::Error::Config(why)) => {
                return reply(
                    StatusCode::BAD_REQUEST,
                    &json!({ "error": "bad_folder", "detail": why }),
                )
            }
            Err(_) => return refuse(StatusCode::BAD_REQUEST, "folder_unusable"),
        },
    };
    let out = json!({ "kind": t.kind(), "path": t.path() });
    let data = out.to_string();
    let saved = target::put(&w.store, &user, w.host.now_ms(), &t, |c| {
        w.host
            .audit(c, &user, TARGET_ACTION, "backups_targets", &data)
    });
    match saved {
        Ok(()) => reply(StatusCode::OK, &out),
        Err(_) => refuse(StatusCode::INTERNAL_SERVER_ERROR, "target_not_saved"),
    }
}
