//! Postmark delivery events (one JSON object per POST, keyed by `RecordType`).
//! Hard bounce and spam complaint suppress the address; delivery stamps the outbox
//! row only. Other record types (opens, clicks, ...) are accepted and ignored.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::Value;

use super::suppress::{self, Reason};
use super::Reply;
use crate::lists::Sealer;

/// Bounce types that mean the address will not accept mail.
const HARD: &[&str] = &["HardBounce", "BadEmailAddress", "ManuallyDeactivated"];

/// Apply one event.
pub fn apply<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    v: &Value,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let msg_id = v["MessageID"].as_str();
    match v["RecordType"].as_str() {
        Some("Bounce") => {
            let hard = v["Type"].as_str().is_some_and(|t| HARD.contains(&t))
                || v["Inactive"].as_bool() == Some(true);
            if !hard {
                return Ok(Reply::Accepted);
            }
            add(ctx, s, v, Reason::HardBounce, msg_id, now_ms)
        }
        Some("SpamComplaint") => add(ctx, s, v, Reason::Complaint, msg_id, now_ms),
        Some("Delivery") => {
            let Some(id) = msg_id else {
                return Ok(Reply::BadRequest);
            };
            ctx.execute(
                "UPDATE mail_outbox SET delivered_ms = COALESCE(delivered_ms, ?2), updated_ms = ?2
                 WHERE provider_id = ?1 AND status = 'sent'",
                &[&id, &now_ms],
            )?;
            Ok(Reply::Accepted)
        }
        Some(_) => Ok(Reply::Accepted),
        None => Ok(Reply::BadRequest),
    }
}

fn add<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    v: &Value,
    why: Reason,
    msg_id: Option<&str>,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let email = v["Email"].as_str().unwrap_or_default();
    Ok(
        match suppress::suppress(ctx, s, email, why, msg_id, now_ms)? {
            true => Reply::Accepted,
            false => Reply::BadRequest,
        },
    )
}
