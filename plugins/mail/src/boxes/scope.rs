//! Per-address scope for `mail.read` / `mail.reply`. The role check (RBAC, live) comes
//! first and is the host's; this narrows it: a principal with no grant rows for a
//! permission sees every address, with rows only the addresses named.

use lilith_sdk::caps::{CapError, Ctx};

/// Permission ids (registered in plugin.toml).
pub const ADDRESSES: &str = "mail.addresses";
pub const READ: &str = "mail.read";
pub const REPLY: &str = "mail.reply";

/// Addresses `principal` may use under `perm`; None means every address.
pub fn addresses<H>(
    ctx: &Ctx<'_, H>,
    principal: &str,
    perm: &str,
) -> Result<Option<Vec<i64>>, CapError> {
    let rows: Vec<(i64,)> = ctx.all(
        "SELECT address_id FROM mail_address_grants WHERE principal = ?1 AND perm = ?2
         ORDER BY address_id",
        &[&principal, &perm],
    )?;
    Ok((!rows.is_empty()).then(|| rows.into_iter().map(|r| r.0).collect()))
}

/// May `principal` use `address` under `perm` (role already checked)?
pub fn allows<H>(
    ctx: &Ctx<'_, H>,
    principal: &str,
    perm: &str,
    address: i64,
) -> Result<bool, CapError> {
    Ok(addresses(ctx, principal, perm)?.is_none_or(|a| a.contains(&address)))
}

/// Name one more address for `principal` under `perm` (idempotent).
pub fn grant<H>(
    ctx: &Ctx<'_, H>,
    principal: &str,
    perm: &str,
    address: i64,
    now_ms: i64,
) -> Result<(), CapError> {
    if perm != READ && perm != REPLY {
        return Err(CapError::Backend(format!(
            "{perm} is not scoped per address"
        )));
    }
    ctx.execute(
        "INSERT INTO mail_address_grants (principal, perm, address_id, created_ms)
         VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
        &[&principal, &perm, &address, &now_ms],
    )?;
    Ok(())
}

/// Threads `principal` may read, newest first (scope applied in SQL).
pub fn threads<H>(
    ctx: &Ctx<'_, H>,
    principal: &str,
    limit: i64,
) -> Result<Vec<(i64, i64, String)>, CapError> {
    ctx.all(
        "SELECT t.id, t.address_id, t.subject FROM mail_threads t
         WHERE NOT EXISTS (SELECT 1 FROM mail_address_grants WHERE principal = ?1 AND perm = ?2)
            OR t.address_id IN (SELECT address_id FROM mail_address_grants
                WHERE principal = ?1 AND perm = ?2)
         ORDER BY t.last_ms DESC, t.id DESC LIMIT ?3",
        &[&principal, &READ, &limit],
    )
}
