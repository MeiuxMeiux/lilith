//! Q13-02c: name-list checks for `plugin.toml`: `requires`, `secrets`, `settings`.
//! Every refusal names the field (and index) so an install error points at the line.

use crate::Manifest;

/// Most entries `requires` or `secrets` may list.
pub const MAX_LIST: usize = 64;
/// Byte cap shared by plugin ids, `requires`/`secrets` names and the `settings` file name.
pub const MAX_ID: usize = 48;

/// First id segments core owns: every core table prefix (BETA-PL-03). A plugin's tables
/// are `<id>_*`, so id `ledger` would own `ledger_caps` and `audit-x` could shadow a future
/// `audit_x_*`; `id` or `id-*` for any of these is refused. A guard test in kernel plugins
/// checks every core `CREATE TABLE` against this list. `rp` = WebAuthn relying-party
/// origins (`rp_origins`, HEARTH-01 V4): reserved, not renamed, so old dbs open unchanged.
pub(crate) const RESERVED: &[&str] = &[
    "admin", "agent", "app", "audit", "device", "font", "fonts", "held", "invites", "jobs",
    "kernel", "ledger", "lilith", "magic", "member", "owner", "passkey", "passkeys", "plugin",
    "rbac", "recovery", "role", "roles", "rp", "session", "sessions", "setup", "skin", "sqlite",
    "storage", "user", "users", "vault", "webauthn",
];

/// True when `id`'s first `-` segment is a [`RESERVED`] core prefix.
pub(crate) fn reserved_id(id: &str) -> bool {
    RESERVED.contains(&id.split('-').next().unwrap_or(id))
}

/// Plugin id: `[a-z][a-z0-9-]*`, at most [`MAX_ID`] bytes, no trailing or doubled `-`,
/// not [`reserved_id`].
pub(crate) fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    !reserved_id(id)
        && !b.is_empty()
        && b.len() <= MAX_ID
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
        && !id.ends_with('-')
        && !id.contains("--")
}

/// Secret / settings name: `[a-z0-9][a-z0-9_.-]*`, at most [`MAX_ID`] bytes, no `..`.
/// The byte set already excludes `/`, `\`, NUL, spaces and absolute paths.
pub(crate) fn valid_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= MAX_ID
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'.' | b'-')
        })
        && !s.contains("..")
}

/// A secret name: 1-3 `/`-joined [`valid_name`] segments (`sms/twilio_basic`; the vault
/// grants by prefix). Settings and other names stay one segment.
pub(crate) fn valid_secret(s: &str) -> bool {
    s.len() <= MAX_ID && s.split('/').count() <= 3 && s.split('/').all(valid_name)
}

/// `field`: at most [`MAX_LIST`] entries, each passing `ok`, none twice.
fn list(field: &str, xs: &[String], ok: fn(&str) -> bool, rule: &str) -> Result<(), String> {
    if xs.len() > MAX_LIST {
        return Err(format!("{field}: {} entries, at most {MAX_LIST}", xs.len()));
    }
    for (i, x) in xs.iter().enumerate() {
        if !ok(x) {
            return Err(format!("{field}[{i}] {x:?} must be {rule}"));
        }
        if xs[..i].contains(x) {
            return Err(format!("{field}[{i}] {x:?} listed twice"));
        }
    }
    Ok(())
}

/// `requires` (plugin ids, not itself), `secrets` (names) and `settings` (one file name
/// beside the plugin crate root; no directories).
pub(crate) fn fields(m: &Manifest) -> Result<(), String> {
    let id_rule = "a plugin id ([a-z][a-z0-9-]*, <= 48 bytes, not reserved)";
    let name_rule = "[a-z0-9][a-z0-9_.-]*, <= 48 bytes, no '..'";
    list("requires", &m.requires, valid_id, id_rule)?;
    if let Some(i) = m.requires.iter().position(|r| *r == m.id) {
        return Err(format!("requires[{i}] {:?} is the plugin itself", m.id));
    }
    let secret_rule = "1-3 '/'-joined segments of [a-z0-9][a-z0-9_.-]*, <= 48 bytes, no '..'";
    list("secrets", &m.secrets, valid_secret, secret_rule)?;
    match &m.settings {
        Some(s) if !valid_name(s) => Err(format!("settings {s:?} must be {name_rule}")),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "manifest_check_tests.rs"]
mod tests;

impl Manifest {
    /// Prefix every table, index, trigger and view of this plugin must start with.
    pub fn table_prefix(&self) -> String {
        format!("{}_", self.id.replace('-', "_"))
    }
}
