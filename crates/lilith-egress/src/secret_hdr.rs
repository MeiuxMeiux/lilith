//! Secret request headers (cards V2-07c, V2-07d). A header value that came from the vault
//! is a [`SecretHeader`]: zeroized on drop, never `Clone`, `Debug` prints its ref form, read
//! only at the wire via [`SecretHeader::expose`]. The recorder uses [`scrub_pairs`] so an
//! echoed secret is written to a fixture with the ref in its place. [`parse_ref`] is the one
//! reader of the two accepted ref forms; any other text around a ref is `Malformed`.

use std::fmt;

use zeroize::Zeroizing;

/// Header-value marker a caller sends instead of a secret.
pub const SECRET_REF: &str = "lilith-secret-ref:";
/// The only scheme form: literal `Bearer`, one space, then the marker (RFC 6750).
pub const BEARER_REF: &str = "Bearer lilith-secret-ref:";

/// What a header value asks for. Only the whole value is ever a ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefForm<'a> {
    /// No marker anywhere: sent as is.
    Plain,
    /// `lilith-secret-ref:<name>`: the vault value is the whole header value.
    Whole(&'a str),
    /// `Bearer lilith-secret-ref:<name>`: wire value `Bearer <secret>`.
    Bearer(&'a str),
    /// A marker with other text around it, or an invalid name: refuse, never substitute.
    Malformed,
}

/// Classify one header value (names: 1..=128 of `[A-Za-z0-9._-:/]`).
pub fn parse_ref(v: &str) -> RefForm<'_> {
    let ok = |n: &str| {
        let c = |b: u8| b.is_ascii_alphanumeric() || b"._-:/".contains(&b);
        !n.is_empty() && n.len() <= 128 && n.bytes().all(c)
    };
    let (name, bearer) = if let Some(n) = v.strip_prefix(SECRET_REF) {
        (n, false)
    } else if let Some(n) = v.strip_prefix(BEARER_REF) {
        (n, true)
    } else if v.contains(SECRET_REF) {
        return RefForm::Malformed;
    } else {
        return RefForm::Plain;
    };
    match (ok(name), bearer) {
        (false, _) => RefForm::Malformed,
        (true, false) => RefForm::Whole(name),
        (true, true) => RefForm::Bearer(name),
    }
}

/// One secret header: lowercase header name, the vault ref name, and the wire value.
pub struct SecretHeader {
    header: String,
    ref_name: String,
    bearer: bool,
    value: Zeroizing<String>,
}

impl SecretHeader {
    /// The vault value is the whole header value; copied straight into zeroizing storage.
    pub fn new(header: &str, ref_name: &str, value: &str) -> Self {
        Self::build(header, ref_name, false, value)
    }

    /// The vault value is a raw token; the wire value is `Bearer <token>`.
    pub fn bearer(header: &str, ref_name: &str, token: &str) -> Self {
        Self::build(header, ref_name, true, token)
    }

    fn build(header: &str, ref_name: &str, bearer: bool, secret: &str) -> Self {
        let mut v = Zeroizing::new(String::with_capacity(secret.len() + 7));
        if bearer {
            v.push_str("Bearer ");
        }
        v.push_str(secret);
        Self {
            header: header.to_ascii_lowercase(),
            ref_name: ref_name.to_string(),
            bearer,
            value: v,
        }
    }

    pub fn header(&self) -> &str {
        &self.header
    }

    pub fn ref_name(&self) -> &str {
        &self.ref_name
    }

    /// The ref form that stands in for the value everywhere but the wire.
    pub fn marker(&self) -> String {
        let scheme = if self.bearer { "Bearer " } else { "" };
        format!("{scheme}{SECRET_REF}{}", self.ref_name)
    }

    /// The plaintext wire value. Call only at the wire write.
    pub fn expose(&self) -> &str {
        &self.value
    }

    /// (vault secret without the scheme, ref name), for scrubbing.
    pub(crate) fn pair(&self) -> (&str, &str) {
        let skip = if self.bearer { 7 } else { 0 };
        (&self.value[skip..], &self.ref_name)
    }
}

impl fmt::Debug for SecretHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:?}, {:?})", self.header, self.marker())
    }
}

/// [`scrub_pairs`] over secret headers (an echoed `Bearer <token>` keeps the Bearer form).
#[cfg(test)]
pub(crate) fn scrub(text: &[u8], secrets: &[SecretHeader]) -> Vec<u8> {
    let pairs: Vec<_> = secrets.iter().map(SecretHeader::pair).collect();
    scrub_pairs(text, &pairs)
}

/// Replace every occurrence of a vault value in `text` with `lilith-secret-ref:<name>`;
/// `pairs` are (value, ref name) of secret headers and form fields.
pub(crate) fn scrub_pairs(text: &[u8], pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut out = text.to_vec();
    for (secret, name) in pairs {
        let needle = secret.as_bytes();
        let marker = format!("{SECRET_REF}{name}");
        let mut next = Vec::with_capacity(out.len());
        let mut i = 0;
        while i < out.len() && !needle.is_empty() {
            if out[i..].starts_with(needle) {
                next.extend_from_slice(marker.as_bytes());
                i += needle.len();
            } else {
                next.push(out[i]);
                i += 1;
            }
        }
        next.extend_from_slice(&out[i..]);
        out = next;
    }
    out
}

#[cfg(test)]
#[path = "secret_hdr_tests.rs"]
mod tests;
