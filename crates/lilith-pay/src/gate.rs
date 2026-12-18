//! Age gate: a versioned, HMAC-SHA256 signed proof that a visitor passed a min-age
//! check. Value: `v1.<min_age>.<expires_unix>.<64 hex mac>`. The key comes from the
//! host vault at call time; it is never a const, env var or file in this crate.
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Cookie name; `__Host-` pins it to this origin, Secure, Path=/ and no Domain.
pub const COOKIE: &str = "__Host-agegate";
/// Shortest key accepted (bytes).
pub const MIN_KEY: usize = 32;
const VERSION: &str = "v1";
const MAC_HEX: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateError {
    Expired,
    BadMac,
    BadFormat,
    /// Key shorter than `MIN_KEY`.
    BadKey,
}

#[derive(Debug, Clone, Copy)]
pub struct AgeGate;

impl AgeGate {
    /// Sign a proof for `min_age`, valid from `now` for `ttl` seconds.
    pub fn sign(min_age: u8, now: u64, ttl: u64, key: &[u8]) -> Result<String, GateError> {
        let exp = now.checked_add(ttl).ok_or(GateError::BadFormat)?;
        let tag = mac(key, min_age, exp)?.finalize().into_bytes();
        Ok(format!("{VERSION}.{min_age}.{exp}.{}", hex(&tag)))
    }

    /// Check format, then MAC (constant time), then expiry. Returns the proven min age.
    pub fn verify(value: &str, now: u64, key: &[u8]) -> Result<u8, GateError> {
        let (min_age, exp, tag) = parse(value).ok_or(GateError::BadFormat)?;
        mac(key, min_age, exp)?
            .verify_slice(&tag)
            .map_err(|_| GateError::BadMac)?;
        if now >= exp {
            return Err(GateError::Expired);
        }
        Ok(min_age)
    }

    /// The Set-Cookie value for a signed proof.
    pub fn cookie(value: &str, ttl: u64) -> String {
        format!("{COOKIE}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={ttl}")
    }
}

fn mac(key: &[u8], min_age: u8, exp: u64) -> Result<HmacSha256, GateError> {
    if key.len() < MIN_KEY {
        return Err(GateError::BadKey);
    }
    let mut m = <HmacSha256 as KeyInit>::new_from_slice(key).map_err(|_| GateError::BadKey)?;
    m.update(format!("lilith-agegate|{VERSION}|{min_age}|{exp}").as_bytes());
    Ok(m)
}

fn parse(value: &str) -> Option<(u8, u64, Vec<u8>)> {
    let mut parts = value.split('.');
    let (v, age, exp, tag) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || v != VERSION || tag.len() != MAC_HEX {
        return None;
    }
    Some((digits(age)?, digits(exp)?, unhex(tag)?))
}

/// Canonical decimal only: no sign, no leading zero (except "0"), no overflow.
fn digits<T: std::str::FromStr>(s: &str) -> Option<T> {
    let canonical = !s.is_empty()
        && s.len() <= 20
        && s.bytes().all(|b| b.is_ascii_digit())
        && (s == "0" || !s.starts_with('0'));
    if canonical {
        s.parse().ok()
    } else {
        None
    }
}

fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(H[usize::from(b >> 4)]));
        s.push(char::from(H[usize::from(b & 15)]));
    }
    s
}

/// Lowercase hex only, so one MAC has exactly one encoding.
fn unhex(s: &str) -> Option<Vec<u8>> {
    let nib = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    s.as_bytes()
        .chunks(2)
        .map(|p| Some(nib(p[0])? << 4 | nib(*p.get(1)?)?))
        .collect()
}
