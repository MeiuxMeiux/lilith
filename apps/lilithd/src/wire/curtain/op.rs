//! Operator verbs for the curtain (DS-34): a product's host binary forwards
//! `<bin> curtain on|off|status|link <label> [days]` here, run on the box by the operator.
//! No owner or session is needed: the actor is `operator` and every change is audited
//! through the same service the admin API uses. Enables the plugin when it is off
//! (additive); setting the state it already has writes nothing.

use super::{service, ID};
use crate::Booted;

/// The actor written on the switch row and the audit event.
pub const ACTOR: &str = "operator";
const DAY_MS: i64 = 86_400_000;
const USAGE: &str = "curtain on|off|status|link <label> [days]";

/// Run one operator verb; Ok = the line to print (a link token is printed once, here only).
pub fn run(b: &Booted, args: &[String]) -> Result<String, String> {
    let verb = args.first().map(String::as_str);
    if verb == Some("status") {
        return status(b);
    }
    let plugins = &b.state.plugins;
    if !plugins.is_enabled(ID).map_err(|e| e.to_string())? {
        plugins
            .enable(ID)
            .map_err(|e| format!("enable {ID}: {e}"))?;
    }
    let svc = service(&b.state.store);
    match (verb, args.get(1)) {
        (Some(v @ ("on" | "off")), None) => {
            let on = v == "on";
            let now = svc.state().map_err(|e| e.to_string())?;
            if now.on == on {
                return Ok(format!("curtain already {v} (no change)"));
            }
            svc.set(ACTOR, on, None).map_err(|e| e.to_string())?;
            Ok(format!("curtain {v} (audited, actor {ACTOR})"))
        }
        (Some("link"), Some(label)) => {
            let days = match args.get(2) {
                Some(d) => d.parse::<i64>().map_err(|_| format!("days: {d:?}"))?,
                None => 14,
            };
            let (link, token) = svc
                .mint(ACTOR, label, days.saturating_mul(DAY_MS))
                .map_err(|e| e.to_string())?;
            Ok(format!(
                "preview link {} ({}), expires_at {}:\n  /p/curtain/enter/{token}",
                link.id, link.label, link.expires_at
            ))
        }
        _ => Err(format!("usage: {USAGE}")),
    }
}

fn status(b: &Booted) -> Result<String, String> {
    let enabled = b.state.plugins.is_enabled(ID).map_err(|e| e.to_string())?;
    if !enabled {
        return Ok("curtain off (plugin enabled: false; never switched)".into());
    }
    let s = service(&b.state.store).state().map_err(|e| e.to_string())?;
    let on = if s.on { "on" } else { "off" };
    Ok(format!(
        "curtain {on} (plugin enabled: {enabled}, teaser {})",
        s.teaser
    ))
}
