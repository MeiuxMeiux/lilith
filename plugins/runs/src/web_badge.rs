//! Live nav badge (DD-42): `GET /admin/badge/{source}` -> `{"ok": true, "count": n}` for
//! the shell's Trips entry (a core panel: the catalog names it `runs:todo`). Live seats on
//! runs that have not ended: `unconfirmed` = held or waiting on checks, `unpaid` = confirmed
//! with a balance due, `todo` = either. A session (401), then runs.manage (403).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::model::Result;
use crate::web::{fail, gate, out, St, MANAGE};
use crate::Runs;

const UNCONFIRMED: &str = "s.state IN ('held','pending_checks')";
const UNPAID: &str = "(s.state = 'confirmed' AND s.paid_cents < s.total_cents)";

impl Runs {
    /// The count behind a badge source; `None` for an unknown source.
    pub fn badge(&self, source: &str) -> Result<Option<i64>> {
        let want = match source {
            "unconfirmed" => UNCONFIRMED.to_string(),
            "unpaid" => UNPAID.to_string(),
            "todo" => format!("({UNCONFIRMED} OR {UNPAID})"),
            _ => return Ok(None),
        };
        let q = format!(
            "SELECT count(*) FROM runs_seats s JOIN runs_items r ON r.id = s.run_id
             WHERE r.cancelled = 0 AND r.ends_ms > ?1 AND {want}"
        );
        let now = self.now();
        self.db
            .read(|t| t.one::<(i64,)>(&q, [now]))
            .map(|(n,)| Some(n))
            .map_err(Into::into)
    }
}

async fn badge(State(st): State<St>, h: HeaderMap, Path(source): Path<String>) -> Response {
    out(
        gate(&st, &h, MANAGE).and_then(|_| match st.0.badge(&source) {
            Ok(Some(n)) => Ok(json!({ "ok": true, "count": n })),
            Ok(None) => Err((StatusCode::NOT_FOUND, "unknown_badge")),
            Err(e) => Err(fail(e)),
        }),
    )
}

pub(crate) fn router() -> Router<St> {
    Router::new().route("/admin/badge/{source}", get(badge))
}
