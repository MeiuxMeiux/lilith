//! Ask for a link: same work for every address, limits per address and IP.

use lilith_store::{params, Conn, Store, Ulid};

use super::{tagged, Error, Link, Magic, Requested, Result};

/// The address as compared and hashed: trimmed, lowercase, one `@`, no spaces.
pub(super) fn normal(addr: &str) -> Result<String> {
    let a = addr.trim().to_lowercase();
    let ok = (3..=254).contains(&a.len())
        && a.split('@').count() == 2
        && a.split('@').all(|p| !p.is_empty())
        && !a.chars().any(|c| c.is_whitespace() || c.is_control());
    ok.then_some(a).ok_or(Error::BadAddress)
}

fn new_token() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    Ok(hex::encode(b))
}

/// What the database stores for a link token.
pub(super) fn token_hash(token: &str) -> Vec<u8> {
    tagged(b"lilith-magic-token\0", token)
}

/// The live, active, primary-`member` account owning `addr`, if any.
fn member_for(c: &Conn<'_>, addr: &str) -> Result<Option<Ulid>> {
    let q = "SELECT p.user_id FROM member_profiles p JOIN users u ON u.id = p.user_id
             WHERE lower(trim(p.email)) = ?1 AND p.status = 'active'
               AND u.deleted_at IS NULL AND u.role = 'member'
             ORDER BY p.created_ms LIMIT 1";
    Ok(c.opt::<(Ulid,)>(q, [addr])?.map(|r| r.0))
}

fn count(c: &Conn<'_>, col: &str, h: &[u8], since: i64) -> Result<i64> {
    let q = format!("SELECT COUNT(*) FROM magic_links WHERE {col} = ?1 AND created_ms > ?2");
    Ok(c.one::<(i64,)>(&q, params![h, since])?.0)
}

impl Magic {
    /// Mint a link for `addr` from client `ip`. Every allowed request writes one row and
    /// returns `Ok`; answer [`super::NEUTRAL`] and mail [`Requested::link`] if present.
    pub fn request(&self, store: &Store, addr: &str, ip: &str) -> Result<Requested> {
        let addr = normal(addr)?;
        let (ah, ih) = (
            tagged(b"lilith-magic-addr\0", &addr),
            tagged(b"lilith-magic-ip\0", ip.trim()),
        );
        let token = new_token()?;
        let th = token_hash(&token);
        let now = self.now();
        let (p, since) = (self.policy, now - self.policy.window_ms);
        let mut limited = false;
        let user = store.write(|c| {
            let over = |r: Result<i64>, cap| r.map(|n| n >= cap);
            let ip_over = over(count(c, "ip_hash", &ih, since), p.per_ip);
            let addr_over = over(count(c, "addr_hash", &ah, since), p.per_address);
            let user = member_for(c, &addr);
            match (ip_over, addr_over, user) {
                (Ok(false), Ok(false), Ok(user)) => {
                    c.execute(
                        "INSERT INTO magic_links (id, user_id, token_hash, addr_hash, ip_hash,
                         created_ms, expires_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![Ulid::new(), user, th, ah, ih, now, now + p.ttl_ms],
                    )?;
                    Ok(user)
                }
                (Ok(_), Ok(_), Ok(_)) => {
                    limited = true;
                    Err(lilith_store::Error::Refused("magic link limit".into()))
                }
                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(store_err(e)),
            }
        });
        if limited {
            return Err(Error::Limited);
        }
        let link = user?.map(|user| Link {
            user,
            token,
            expires_ms: now + p.ttl_ms,
        });
        Ok(Requested { link })
    }
}

fn store_err(e: Error) -> lilith_store::Error {
    match e {
        Error::Store(e) => e,
        other => lilith_store::Error::Refused(other.to_string()),
    }
}
