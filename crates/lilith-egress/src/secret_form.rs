//! Secret form bodies (DS-43). An `application/x-www-form-urlencoded` body whose values
//! may come from the vault: each such value is held zeroized, printed in `Debug` as its
//! ref form (`lilith-secret-ref:<name>`), and encoded with the plain fields only at the
//! wire write ([`SecretForm::encode`]). The recorder scrubs them like secret headers.

use std::fmt;

use reqwest::Method;
use zeroize::Zeroizing;

use crate::secret_hdr::SECRET_REF;
use crate::transport::Request;

impl Request {
    /// A urlencoded form body that may hold vault values; encoded only at the wire.
    pub fn secret_form(mut self, method: Method, form: SecretForm) -> Self {
        self.method = method;
        self.body = None;
        self.form = Some(form);
        self.header("content-type", "application/x-www-form-urlencoded")
    }

    /// The secret form body, if any (redacted in Debug).
    pub fn form(&self) -> Option<&SecretForm> {
        self.form.as_ref()
    }

    /// Drop the body and any form (a 301-303 turned into GET).
    pub(crate) fn drop_body(&mut self) {
        self.body = None;
        self.form = None;
    }
}

/// One form value: plain text, or a vault value under its ref name.
enum FormVal {
    Plain(String),
    Secret {
        name: String,
        value: Zeroizing<String>,
    },
}

/// An ordered form body. Never `Clone`; secrets wiped on drop.
#[derive(Default)]
pub struct SecretForm(Vec<(String, FormVal)>);

impl SecretForm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a plain field.
    pub fn plain(mut self, key: &str, value: &str) -> Self {
        self.0.push((key.into(), FormVal::Plain(value.into())));
        self
    }

    /// Add a field whose value came from the vault under `ref_name`.
    pub fn secret(mut self, key: &str, ref_name: &str, value: &str) -> Self {
        let v = FormVal::Secret {
            name: ref_name.into(),
            value: Zeroizing::new(value.into()),
        };
        self.0.push((key.into(), v));
        self
    }

    /// The urlencoded body with secret values in place. Call only at the wire write.
    pub fn encode(&self) -> Zeroizing<Vec<u8>> {
        let mut out = Zeroizing::new(Vec::new());
        for (i, (k, v)) in self.0.iter().enumerate() {
            if i > 0 {
                out.push(b'&');
            }
            enc(&mut out, k);
            out.push(b'=');
            match v {
                FormVal::Plain(p) => enc(&mut out, p),
                FormVal::Secret { value, .. } => enc(&mut out, value),
            }
        }
        out
    }

    /// (vault value, ref name) of every secret field, for scrubbing recordings.
    pub(crate) fn secret_pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().filter_map(|(_, v)| match v {
            FormVal::Secret { name, value } => Some((value.as_str(), name.as_str())),
            FormVal::Plain(_) => None,
        })
    }
}

impl fmt::Debug for SecretForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut l = f.debug_list();
        for (k, v) in &self.0 {
            match v {
                FormVal::Plain(p) => l.entry(&(k, p)),
                FormVal::Secret { name, .. } => l.entry(&(k, format!("{SECRET_REF}{name}"))),
            };
        }
        l.finish()
    }
}

/// `application/x-www-form-urlencoded` byte encoding (space as `+`).
fn enc(out: &mut Vec<u8>, s: &str) {
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'*' => out.push(b),
            b' ' => out.push(b'+'),
            _ => out.extend_from_slice(format!("%{b:02X}").as_bytes()),
        }
    }
}

#[cfg(test)]
#[path = "secret_form_tests.rs"]
mod tests;
