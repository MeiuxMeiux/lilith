//! `GET /status`: the key's recipient + last four, the live path, newest runs and drills.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::{json, Value};

use super::gate::{json as reply, refuse};
use super::BackupsWeb;
use crate::keys;

const NEWEST: &str = "ORDER BY started_at DESC, id DESC LIMIT 20";

pub(crate) async fn status(State(w): State<BackupsWeb>, head: HeaderMap) -> Response {
    if let Err(r) = w.owner(&head, false) {
        return *r;
    }
    w.status()
        .unwrap_or_else(|_| refuse(StatusCode::INTERNAL_SERVER_ERROR, "store"))
}

impl BackupsWeb {
    fn status(&self) -> lilith_store::Result<Response> {
        let key = keys::current(&self.store).ok().flatten();
        let runs: Vec<(String, String, Option<i64>, Option<String>)> = self.store.read(|c| {
            c.all(
                &format!("SELECT id, status, size, error FROM backups_runs {NEWEST}"),
                [],
            )
        })?;
        let drills: Vec<(String, String, Option<String>, Option<String>)> =
            self.store.read(|c| {
                c.all(
                    &format!("SELECT id, status, path, error FROM backups_drills {NEWEST}"),
                    [],
                )
            })?;
        let runs: Vec<Value> = runs
            .into_iter()
            .map(|(id, status, size, error)| json!({ "id": id, "status": status, "size": size, "error": error }))
            .collect();
        let drills: Vec<Value> = drills
            .into_iter()
            .map(|(id, status, path, error)| json!({ "id": id, "status": status, "path": path, "error": error }))
            .collect();
        let key = key.map(|k| json!({ "recipient": k.recipient, "last4": k.last4 }));
        let live = self.paths.db.display().to_string();
        let t = crate::target::current(&self.store).unwrap_or(crate::target::Target::Bucket);
        let target = json!({ "kind": t.kind(), "path": t.path() });
        Ok(reply(
            StatusCode::OK,
            &json!({ "key": key, "live": live, "target": target, "runs": runs, "drills": drills }),
        ))
    }
}
