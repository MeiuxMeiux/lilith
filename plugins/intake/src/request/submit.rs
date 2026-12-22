//! Take a public request. The rules (lead, horizon, weekday, blackout, length) are
//! checked before the transaction in the request's venue zone (DS-109); inside one
//! `BEGIN IMMEDIATE`: due holds expire, then the per-address limits (open count, hourly) and the busy checks, then the insert.
//! Spam is kept (status spam) and skips the limits, so a bot learns nothing.

use lilith_anansi::Verdict;
use lilith_store::Ulid;
use serde_json::Value;

use super::{guard::Allow, model::NewRequest, model::ReqStatus, rules::ReqRules, tx};
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

/// Longest name, email, source and one detail value (characters).
pub const MAX_NAME: usize = 120;
pub const MAX_EMAIL: usize = 254;
pub const MAX_DETAIL: usize = 4000;
/// Most detail fields one request may carry.
pub const MAX_DETAILS: usize = 24;

fn bad(m: &str) -> IntakeError {
    IntakeError::Invalid(m.into())
}

fn short(v: &str, max: usize) -> bool {
    !v.trim().is_empty() && v.chars().count() <= max && !v.contains('\0')
}

/// The address as stored: trimmed, lower case, one `@` with text on both sides.
pub(crate) fn email(v: &str) -> Result<String> {
    let e = v.trim().to_lowercase();
    let ok = short(&e, MAX_EMAIL)
        && e.split_once('@').is_some_and(|(a, b)| {
            !a.is_empty() && b.contains('.') && !b.contains('@') && !e.contains(char::is_whitespace)
        });
    ok.then_some(e).ok_or_else(|| bad("email"))
}

fn details(d: &serde_json::Map<String, Value>) -> Result<String> {
    if d.len() > MAX_DETAILS {
        return Err(bad("details: too many fields"));
    }
    for (k, v) in d {
        let ok = short(k, 40) && v.as_str().is_some_and(|s| s.chars().count() <= MAX_DETAIL);
        if !ok || v.as_str().is_some_and(|s| s.contains('\0')) {
            return Err(bad("details: short string values only"));
        }
    }
    Ok(Value::Object(d.clone()).to_string())
}

impl Intake {
    /// Store a request under the live rules; the verdict decides new, flagged or spam.
    /// Its zone is the tour stop for the date, else the owner tz.
    pub fn submit_request(&self, n: &NewRequest<'_>, verdict: Verdict) -> Result<Ulid> {
        self.submit_request_at(n, "", verdict)
    }

    /// [`Self::submit_request`] in the venue zone `zone` (DS-109: offered, tour or owner
    /// tz, else refused; empty = the default). The stored `tz` and `day` are the venue's.
    pub fn submit_request_at(
        &self,
        n: &NewRequest<'_>,
        zone: &str,
        verdict: Verdict,
    ) -> Result<Ulid> {
        let r = self.req_rules();
        if !r.enabled {
            return Err(IntakeError::RequestsOff);
        }
        let mail = email(n.email)?;
        if !short(n.name, MAX_NAME) || n.source.chars().count() > 64 {
            return Err(bad("name or source"));
        }
        let det = details(&n.details)?;
        let r = r.for_request(zone, n.start_ms)?;
        let now = self.now();
        let day = r.check(now, n.start_ms, n.end_ms)?;
        self.free(n.start_ms, n.end_ms)?;
        let (status, flagged) = match verdict {
            Verdict::Ham => (ReqStatus::New, false),
            Verdict::Suspect => (ReqStatus::New, true),
            Verdict::Spam | Verdict::Tarpit => (ReqStatus::Spam, true),
        };
        let id = Ulid::new();
        let ids = id.to_string();
        self.store.write(|t| {
            tx::expire_due(t, now)?;
            if status != ReqStatus::Spam {
                if let Some(e) = limits(t, &r, now, &mail)? {
                    return Ok(Err(e));
                }
                if tx::on_day(t, now, &day, "")? >= r.per_day {
                    let max = u32::try_from(r.per_day).unwrap_or(1);
                    return Ok(Err(IntakeError::DayFull {
                        date: day.clone(),
                        max,
                    }));
                }
                let span = (n.start_ms, n.end_ms);
                if let Some(e) = self.guard(t, &r, now, span, "", Allow::default())? {
                    return Ok(Err(e));
                }
            }
            t.execute(
                "INSERT INTO intake_requests (id, email, name, details, source, flagged,
                 start_ms, end_ms, day, tz, status, created_ms, updated_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
                (
                    &ids,
                    &mail,
                    n.name.trim(),
                    &det,
                    n.source,
                    flagged,
                    n.start_ms,
                    n.end_ms,
                    &day,
                    &r.tz,
                    status.as_str(),
                    now,
                ),
            )?;
            tx::log(t, &ids, "submit", None, status, "public", "", false, now)?;
            Ok(Ok(()))
        })??;
        Ok(id)
    }
}

/// Open requests and requests in the last hour from one address.
fn limits(
    t: &lilith_store::Conn<'_>,
    r: &ReqRules,
    now: i64,
    mail: &str,
) -> lilith_store::Result<Option<IntakeError>> {
    let (open,) = t.one::<(i64,)>(
        "SELECT COUNT(*) FROM intake_requests WHERE email = ?1 AND status IN ('new', 'held')",
        [mail],
    )?;
    if open >= r.max_open {
        return Ok(Some(IntakeError::TooManyOpen { max: r.max_open }));
    }
    let (hour,) = t.one::<(i64,)>(
        "SELECT COUNT(*) FROM intake_requests WHERE email = ?1 AND created_ms > ?2",
        (mail, now - 3_600_000),
    )?;
    Ok((hour >= r.per_hour).then_some(IntakeError::EmailLimited))
}
