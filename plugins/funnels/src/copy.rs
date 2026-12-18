//! A variant's words (the `body` column, JSON): headline, text, button and, on a capture
//! step, the consent line the visitor agrees to. Plain text only; pages escape it.

use serde_json::{json, Value};

use crate::book::{event, Book};
use crate::error::{invalid, Error, Result};

/// What a variant says. Missing fields read as empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Copy {
    pub headline: String,
    pub text: String,
    pub button: String,
    pub consent: String,
}

const CAPS: [(&str, usize); 4] = [
    ("headline", 160),
    ("text", 4000),
    ("button", 60),
    ("consent", 2000),
];

impl Copy {
    fn from_json(v: &Value) -> Self {
        let f = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        Self {
            headline: f("headline"),
            text: f("text"),
            button: f("button"),
            consent: f("consent"),
        }
    }
    fn to_json(&self) -> Value {
        json!({ "headline": self.headline, "text": self.text,
                "button": self.button, "consent": self.consent })
    }
    fn check(&self) -> Result<()> {
        let vals = [&self.headline, &self.text, &self.button, &self.consent];
        for ((name, cap), v) in CAPS.iter().zip(vals) {
            if v.len() > *cap || v.chars().any(|c| c.is_control() && c != '\n') {
                return invalid(name);
            }
        }
        Ok(())
    }
}

impl Book {
    /// Set a variant's words (audited).
    pub fn set_copy(&self, actor: &str, variant: &str, copy: &Copy) -> Result<()> {
        copy.check()?;
        let body = copy.to_json().to_string();
        let n = self.store.write_audited(|c| {
            let q = "UPDATE funnels_variants SET body = ?2 WHERE id = ?1";
            let n = c.execute(q, (variant, &body))?;
            Ok((
                n,
                (n > 0)
                    .then(|| event(actor, "funnels.copy", variant))
                    .flatten(),
            ))
        })?;
        if n == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// A variant's words; a missing variant is [`Error::NotFound`].
    pub fn copy(&self, variant: &str) -> Result<Copy> {
        let q = "SELECT body FROM funnels_variants WHERE id = ?1";
        let row = self.store.read(|c| c.opt::<(String,)>(q, [variant]))?;
        let (body,) = row.ok_or(Error::NotFound)?;
        let v = serde_json::from_str(&body).unwrap_or(Value::Null);
        Ok(Copy::from_json(&v))
    }
}
