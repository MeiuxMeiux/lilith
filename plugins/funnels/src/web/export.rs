//! `GET /p/funnels/admin/{slug}/leads/export`: the owner takes a funnel's leads out as
//! CSV (address, status, consent, day). Needs `funnels.leads` AND a fresh step-up; the
//! read and one `funnels.leads.export` audit row (slug and count, never an address)
//! share one write. Cells are formula-safe (`'` before `= + - @`, tab, CR).

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_store::AuditEvent;
use serde_json::json;

use super::admin::{out, LEADS, R, STORE};
use super::Web;
use crate::book::Book;
use crate::error::{Error, Result};

pub const ACTION: &str = "funnels.leads.export";

pub fn router(w: Web) -> Router {
    Router::new()
        .route("/admin/{slug}/leads/export", get(export))
        .with_state(w)
}

/// The caller, signed in, holding `funnels.leads`, freshly stepped up.
fn gate(w: &Web, head: &HeaderMap) -> R<String> {
    let who = w
        .session
        .who(head)
        .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))?;
    if !w.session.can(&who, LEADS) {
        return Err((StatusCode::FORBIDDEN, "forbidden"));
    }
    if !w.session.stepped_up(head) {
        return Err((StatusCode::UNAUTHORIZED, "step_up_required"));
    }
    Ok(who)
}

async fn export(State(w): State<Web>, Path(slug): Path<String>, head: HeaderMap) -> Response {
    let rows = gate(&w, &head).and_then(|who| {
        let (id, _) = w
            .book
            .funnel(&slug)
            .map_err(|_| STORE)?
            .ok_or((StatusCode::NOT_FOUND, "no_funnel"))?;
        w.book.export(&who, &id, &slug).map_err(|_| STORE)
    });
    let rows = match rows {
        Ok(r) => r,
        Err(e) => {
            let step = e.1 == "step_up_required";
            let mut r = out(Err(e));
            if step {
                // Same hint as lilith-auth: the panel prompts for step-up, then retries.
                let hint = HeaderValue::from_static("StepUp max_age=300");
                r.headers_mut().insert(header::WWW_AUTHENTICATE, hint);
            }
            return r;
        }
    };
    let mut body = String::from("address,status,consent,day\r\n");
    for r in &rows {
        let cells = [r[0].as_str(), &r[1], &r[2], &r[3]].map(cell);
        body.push_str(&cells.join(","));
        body.push_str("\r\n");
    }
    let name: String = slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let disp = format!("attachment; filename=\"{name}-leads.csv\"");
    let head = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
        (header::CONTENT_DISPOSITION, disp),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    (StatusCode::OK, head, body).into_response()
}

/// One quoted CSV cell; a leading formula character is defused with `'`.
pub fn cell(v: &str) -> String {
    let risky = v.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let v = v.replace('"', "\"\"");
    if risky {
        format!("\"'{v}\"")
    } else {
        format!("\"{v}\"")
    }
}

/// `YYYY-MM-DD` (UTC) of a ms timestamp.
pub fn day(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

impl Book {
    /// Every lead of `funnel` unsealed (address, status, consent, day), oldest first,
    /// read in the same write as its audit row. Unsealing goes through the `Sealer` port.
    pub fn export(&self, actor: &str, funnel: &str, slug: &str) -> Result<Vec<[String; 4]>> {
        type Row = (Vec<u8>, String, String, i64);
        let q = "SELECT email_sealed, status, consent, created_at FROM funnels_leads \
                 WHERE funnel_id = ?1 ORDER BY created_at, rowid";
        let raw = self.store.write_audited(|c| {
            let rows = c.all::<Row>(q, [funnel])?;
            let ev = AuditEvent {
                actor: actor.into(),
                action: ACTION.into(),
                target: funnel.into(),
                data: json!({ "funnel": slug, "rows": rows.len() }).to_string(),
            };
            Ok((rows, Some(ev)))
        })?;
        raw.into_iter()
            .map(|(sealed, status, consent, at)| {
                let plain = self.sealer.open(&sealed).map_err(Error::Seal)?;
                let addr = String::from_utf8(plain).map_err(|_| Error::Seal("not utf-8".into()))?;
                Ok([addr, status, consent, day(at)])
            })
            .collect()
    }
}
