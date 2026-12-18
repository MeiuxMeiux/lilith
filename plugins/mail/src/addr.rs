//! Addresses at rest (M8-04c): only Sealer ciphertext plus a keyed hash is written.
//! The hash (one domain for outbox and suppressions) is what triggers and lookups match;
//! the plaintext is opened in memory only, inside [`Zeroizing`].

use lilith_sdk::caps::CapError;
use zeroize::Zeroizing;

use crate::lists::token::keyed;
use crate::lists::Sealer;

/// MAC domain of the address hash (shared by outbox `to_hash` and suppression `addr_hash`).
const DOMAIN: &str = "mail.addr";

/// Canonical form that is hashed: trimmed, ASCII-lowercased.
pub fn canon(addr: &str) -> String {
    addr.trim().to_ascii_lowercase()
}

/// Keyed hash (hex) of the canonical address.
pub fn hash(s: &dyn Sealer, addr: &str) -> String {
    keyed(s, DOMAIN, canon(addr).as_bytes())
}

/// Seal `addr` as given; returns (ciphertext, keyed hash).
pub fn seal(s: &dyn Sealer, addr: &str) -> Result<(Vec<u8>, String), CapError> {
    let ct = s.seal(addr.as_bytes()).map_err(seal_err)?;
    Ok((ct, hash(s, addr)))
}

/// Open a sealed address into zeroizing memory.
pub fn open(s: &dyn Sealer, ct: &[u8]) -> Result<Zeroizing<String>, CapError> {
    let pt = Zeroizing::new(s.open(ct).map_err(seal_err)?);
    let text = std::str::from_utf8(&pt).map_err(|_| seal_err("not utf-8".into()))?;
    Ok(Zeroizing::new(text.to_owned()))
}

/// Two-label public suffixes where `a@brand.co.uk` is still the real domain.
const TWO_LABEL: [&str; 8] = [
    "co.uk", "org.uk", "com.au", "co.nz", "com.br", "co.jp", "co.za", "com.mx",
];

/// Guardrail W8-04: mail goes out from the real domain, never a subdomain
/// inbox. Refuses `x@mail.brand.com`; accepts `Name <x@brand.com>` and `x@brand.co.uk`.
pub fn check_from(from: &str) -> Result<(), CapError> {
    let a = from
        .rsplit_once('<')
        .map_or(from, |(_, r)| r.trim_end_matches('>'));
    let host = canon(a.rsplit_once('@').map_or("", |(_, h)| h));
    // An address literal has no subdomains (a dev host sends from `x@127.0.0.1`).
    let lit = host.trim_start_matches('[').trim_end_matches(']');
    if lit.parse::<std::net::IpAddr>().is_ok() {
        return Ok(());
    }
    let base = if TWO_LABEL.iter().any(|t| host.ends_with(&format!(".{t}"))) {
        3
    } else {
        2
    };
    match host.split('.').filter(|l| !l.is_empty()).count() {
        n if n > base => Err(CapError::Backend(format!(
            "mail: From domain {host} is a subdomain; send from the real domain"
        ))),
        _ => Ok(()),
    }
}

fn seal_err(e: String) -> CapError {
    CapError::Backend(format!("mail sealer: {e}"))
}

#[cfg(test)]
mod t {
    #[test]
    fn from_must_be_the_real_domain() {
        for ok in [
            "hi@nocturne.example",
            "Nocturne <hi@nocturne.example>",
            "hi@brand.co.uk",
            "no-reply@127.0.0.1",
            "no-reply@[::1]",
        ] {
            assert!(super::check_from(ok).is_ok(), "{ok}");
        }
        for bad in [
            "hi@mail.nocturne.example",
            "N <x@a.b.nocturne.example>",
            "x@m.brand.co.uk",
            "x@1.2.3.4.example",
        ] {
            assert!(super::check_from(bad).is_err(), "{bad}");
        }
    }
}
