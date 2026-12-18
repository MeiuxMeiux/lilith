//! The calendar half of the accept relay: confirm or cancel the request's entry. A
//! corrected booking keeps the uid of the first request in its chain, so the ICS feed
//! shows one event whose SEQUENCE goes up, never a cancel plus a new event.

use lilith_plugin_intake::request::Request;
#[cfg(feature = "calendar")]
use {lilith_plugin_intake::Intake, std::sync::Arc};

use super::Accepts;
#[cfg(feature = "calendar")]
use super::{detail, uid};

#[cfg(not(feature = "calendar"))]
pub fn entry(_: &Accepts, _: &Request, _: bool) -> Result<bool, String> {
    Ok(false)
}

/// Confirm (`live`) or cancel the request's entry; true when a row changed.
#[cfg(feature = "calendar")]
pub fn entry(a: &Accepts, r: &Request, live: bool) -> Result<bool, String> {
    use lilith_plugin_calendar::{Calendar, Entry, Span};
    let uid = uid(&root(&a.intake, r)?);
    let q = "SELECT start_ms, end_ms, status FROM calendar_entries WHERE uid = ?1";
    let have = a.store.read(|c| c.opt::<(i64, i64, String)>(q, [&uid]));
    let have = have.map_err(|e| e.to_string())?;
    let cal = Calendar::new(a.store.clone(), Arc::new(crate::wire::now_ms), "", "");
    let e = |e: lilith_plugin_calendar::CalError| e.to_string();
    if !live {
        let open = have.is_some_and(|h| h.2 != "cancelled");
        return if open {
            cal.cancel_entry(&uid).map_err(e).map(|_| true)
        } else {
            Ok(false)
        };
    }
    if have == Some((r.start_ms, r.end_ms, "confirmed".into())) {
        return Ok(false);
    }
    let entry = Entry {
        uid,
        span: Span {
            start_ms: r.start_ms,
            end_ms: r.end_ms,
        },
        summary: format!("Booked: {}", r.name),
        place: detail(r, "venue"),
        contact: r.email.clone(),
    };
    cal.upsert_entry(&entry).map_err(e).map(|_| true)
}

/// The first request of `r`'s correction chain (`source` = `change:<old id>`).
#[cfg(feature = "calendar")]
fn root(i: &Intake, r: &Request) -> Result<String, String> {
    let (mut id, mut src) = (r.id.clone(), r.source.clone());
    for _ in 0..64 {
        let Some(prev) = src.strip_prefix("change:") else {
            break;
        };
        id = prev.to_string();
        src = i.get_request(&id).map_err(|e| e.to_string())?.source;
    }
    Ok(id)
}
