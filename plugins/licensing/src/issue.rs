//! Keys, leases and revocations. Append-only: issuing, leasing and revoking each insert
//! one row; nothing is updated or removed. No prices, no network.

use lilith_sdk::caps::Ctx;

use crate::key::HumanKey;
use crate::lease::{Lease, DAY_SECS};
use crate::{sign, signer, Error};

/// Lease length and grace window handed to every lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    pub lease_days: u32,
    pub grace_days: u32,
}

impl Default for Terms {
    fn default() -> Self {
        Self {
            lease_days: 30,
            grace_days: 7,
        }
    }
}

/// A new key. `key` is shown to the owner once and never stored.
#[derive(Debug)]
pub struct Issued {
    pub key: HumanKey,
    pub key_id: String,
}

/// Row writes shared with the admin service.
pub(crate) const INSERT_KEY: &str =
    "INSERT INTO licensing_keys (key_id, key_hash, product, plan, seats, expires, created_at) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
pub(crate) const INSERT_REVOCATION: &str =
    "INSERT INTO licensing_revocations (key_id, reason, revoked_at) VALUES (?1, ?2, ?3)";

/// The rules every new key meets.
pub(crate) fn check(of: (&str, &str), seats: u32, expires: i64, now: i64) -> Result<(), Error> {
    if of.0.is_empty() || of.1.is_empty() || seats == 0 || expires <= now {
        let why = "product, plan, seats > 0 and a future expiry";
        return Err(Error::Invalid(why));
    }
    Ok(())
}

/// A fresh license key for `product`/`plan`, `seats` devices, valid until `expires`.
pub fn issue_key<H>(
    ctx: &Ctx<'_, H>,
    (product, plan): (&str, &str),
    seats: u32,
    expires: i64,
    now: i64,
) -> Result<Issued, Error> {
    check((product, plan), seats, expires, now)?;
    let key = HumanKey::generate()?;
    let key_id = key.key_id();
    let hash = key.hash().to_vec();
    ctx.execute(
        INSERT_KEY,
        &[&key_id, &hash, &product, &plan, &seats, &expires, &now],
    )?;
    Ok(Issued { key, key_id })
}

/// Revoke a key: a new revocation row (the key row stays). Renewals stop at once.
pub fn revoke<H>(ctx: &Ctx<'_, H>, key_id: &str, reason: &str, now: i64) -> Result<(), Error> {
    let known: Vec<(String,)> = ctx.all(
        "SELECT key_id FROM licensing_keys WHERE key_id = ?1",
        &[&key_id],
    )?;
    if known.is_empty() {
        return Err(Error::UnknownKey);
    }
    ctx.execute(INSERT_REVOCATION, &[&key_id, &reason, &now])?;
    Ok(())
}

/// Issue or renew a signed lease for `device`; returns the lease text.
pub fn lease<H>(
    ctx: &Ctx<'_, H>,
    typed_key: &str,
    device: &str,
    terms: Terms,
    now: i64,
) -> Result<String, Error> {
    if device.is_empty() || device.len() > 128 {
        return Err(Error::Invalid("device id is 1..=128 bytes"));
    }
    let key = HumanKey::parse(typed_key)?;
    let hash = key.hash().to_vec();
    let rows: Vec<(String, String, String, u32)> = ctx.all(
        "SELECT key_id, product, plan, seats FROM licensing_keys WHERE key_hash = ?1",
        &[&hash],
    )?;
    let (key_id, product, plan, seats) = rows.into_iter().next().ok_or(Error::UnknownKey)?;
    let exp: Vec<(i64,)> = ctx.all(
        "SELECT expires FROM licensing_keys WHERE key_id = ?1",
        &[&key_id],
    )?;
    let key_expires = exp.first().map_or(0, |r| r.0);
    let revoked: Vec<(i64,)> = ctx.all(
        "SELECT id FROM licensing_revocations WHERE key_id = ?1 LIMIT 1",
        &[&key_id],
    )?;
    if !revoked.is_empty() {
        return Err(Error::Revoked);
    }
    if now >= key_expires {
        return Err(Error::KeyExpired);
    }
    let live: Vec<(i64,)> = ctx.all(
        "SELECT COUNT(DISTINCT device) FROM licensing_leases \
         WHERE key_id = ?1 AND device <> ?2 AND expires + grace_days * 86400 >= ?3",
        &[&key_id, &device, &now],
    )?;
    if live.first().map_or(0, |r| r.0) >= i64::from(seats) {
        return Err(Error::SeatsFull);
    }
    let expires = now
        .saturating_add(i64::from(terms.lease_days) * DAY_SECS)
        .min(key_expires);
    let l = Lease {
        device: device.into(),
        expires,
        grace_days: terms.grace_days,
        issued: now,
        key_id: key_id.clone(),
        plan,
        product,
        seats,
    };
    let (signer_id, sk) = signer::load(ctx)?;
    let text = sign::sign(&sk, &l);
    ctx.execute(
        "INSERT INTO licensing_leases (key_id, device, issued, expires, grace_days, signer_id) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        &[
            &key_id,
            &device,
            &now,
            &expires,
            &terms.grace_days,
            &signer_id,
        ],
    )?;
    Ok(text)
}
