//! Live settings in `mail_settings`. The drain reads the kill switch before every
//! message, so flipping it mid-queue stops the next send; the rest stay queued.

use lilith_sdk::caps::{CapError, Ctx};

/// Settings key of the kill switch; value `on` stops all sends.
pub const KILL_SWITCH: &str = "kill_switch";

/// True when the kill switch is on (read live, no cache).
pub fn killed<H>(ctx: &Ctx<'_, H>) -> Result<bool, CapError> {
    let rows: Vec<(String,)> = ctx.all(
        "SELECT value FROM mail_settings WHERE key = ?1",
        &[&KILL_SWITCH],
    )?;
    Ok(rows.first().is_some_and(|r| r.0 == "on"))
}

/// Turn the kill switch on or off.
pub fn set_kill<H>(ctx: &Ctx<'_, H>, on: bool, now_ms: i64) -> Result<(), CapError> {
    let value = if on { "on" } else { "off" };
    ctx.execute(
        "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_ms = excluded.updated_ms",
        &[&KILL_SWITCH, &value, &now_ms],
    )?;
    Ok(())
}
