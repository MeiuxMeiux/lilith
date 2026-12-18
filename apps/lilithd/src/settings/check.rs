//! Server-side check of a settings PUT against the plugin's JSON schema (the subset the
//! panel renders: string, integer, number, boolean, enum, array of enum strings, one
//! level of object). Secrets (`x-lilith-secret`) are never accepted here: they go
//! through the vault. `pattern` and `format` are checked by the panel only (no regex
//! engine in the server). Errors are `(code, dotted key)`.
//! SEC1-P12: a string key whose name looks secret ([`SECRET_WORDS`]) must be flagged
//! `x-lilith-secret` (vault only) or opt out with `x-lilith-plain: true` (a vault ref,
//! not a value), else it is refused as `unflagged_secret`; a string without `maxLength`
//! is capped at [`DEFAULT_MAX_LEN`] chars.

use serde_json::{Map, Value};

pub const SECRET: &str = "x-lilith-secret";
pub const PLAIN: &str = "x-lilith-plain";
pub const DEFAULT_MAX_LEN: f64 = 4096.0;
/// Space-separated name fragments that mark a key as secret-looking.
pub const SECRET_WORDS: &str = "secret passw token api_key apikey private_key credential";
pub type Refusal = (&'static str, String);

fn looks_secret(k: &str, p: &Value) -> bool {
    let k = k.to_ascii_lowercase();
    p.get("type").and_then(Value::as_str) == Some("string")
        && p.get(PLAIN) != Some(&Value::Bool(true))
        && SECRET_WORDS.split(' ').any(|w| k.contains(w))
}

fn num(p: &Value, k: &str) -> Option<f64> {
    p.get(k).and_then(Value::as_f64)
}

fn in_enum(p: &Value, v: &Value) -> bool {
    p.get("enum")
        .and_then(Value::as_array)
        .is_none_or(|e| e.contains(v))
}

fn scalar(p: &Value, v: &Value) -> bool {
    let range = |x: f64| {
        num(p, "minimum").is_none_or(|m| x >= m) && num(p, "maximum").is_none_or(|m| x <= m)
    };
    let ok = match p.get("type").and_then(Value::as_str) {
        Some("string") => v.as_str().is_some_and(|s| {
            let n = s.chars().count() as f64;
            num(p, "minLength").is_none_or(|m| n >= m)
                && n <= num(p, "maxLength").unwrap_or(DEFAULT_MAX_LEN)
        }),
        Some("integer") => v.as_i64().is_some_and(|x| range(x as f64)),
        Some("number") => v.as_f64().is_some_and(range),
        Some("boolean") => v.is_boolean(),
        Some("array") => {
            let item = p.get("items").cloned().unwrap_or(Value::Null);
            item.get("enum").is_some()
                && v.as_array()
                    .is_some_and(|a| a.iter().all(|x| x.is_string() && in_enum(&item, x)))
        }
        _ => false,
    };
    ok && in_enum(p, v)
}

/// Check `input` against `schema` (object level `depth`); returns the clean object.
pub fn check(schema: &Value, input: &Value, depth: u8, at: &str) -> Result<Value, Refusal> {
    let key = |k: &str| {
        if at.is_empty() {
            k.to_string()
        } else {
            format!("{at}.{k}")
        }
    };
    let props = schema
        .get("properties")
        .and_then(Value::as_object)
        .ok_or(("bad_schema", at.to_string()))?;
    let obj = input.as_object().ok_or(("not_an_object", at.to_string()))?;
    let mut out = Map::new();
    for (k, v) in obj {
        let p = props.get(k).ok_or(("unknown_setting", key(k)))?;
        if p.get(SECRET)
            .is_some_and(|s| !s.is_null() && s != &Value::Bool(false))
        {
            return Err(("secret_setting", key(k)));
        }
        if looks_secret(k, p) {
            return Err(("unflagged_secret", key(k)));
        }
        let clean = match p.get("type").and_then(Value::as_str) {
            Some("object") if depth == 0 => check(p, v, 1, &key(k))?,
            _ if scalar(p, v) => v.clone(),
            _ => return Err(("bad_value", key(k))),
        };
        out.insert(k.clone(), clean);
    }
    let required = schema.get("required").and_then(Value::as_array);
    for r in required.into_iter().flatten().filter_map(Value::as_str) {
        let secret = props.get(r).is_some_and(|p| p.get(SECRET).is_some());
        if !secret && !out.contains_key(r) {
            return Err(("missing_setting", key(r)));
        }
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> Value {
        serde_json::from_str(include_str!("../../tests/fixtures/settings.schema.json")).unwrap()
    }

    #[test]
    fn accepts_declared_values_and_refuses_the_rest() {
        let s = schema();
        let good = json!({ "venue": "Nocturne Hall", "capacity": 200, "waitlist": true,
            "theme": "dusk", "days": ["fri"], "mail": { "enabled": true, "hours_before": 24 } });
        assert_eq!(check(&s, &good, 0, ""), Ok(good.clone()));
        let bad = |v: Value| check(&s, &v, 0, "").unwrap_err();
        let base = || good.as_object().unwrap().clone();
        let with = |k: &str, v: Value| {
            let mut m = base();
            m.insert(k.into(), v);
            Value::Object(m)
        };
        assert_eq!(
            bad(with("ticketing_key", json!("x"))),
            ("secret_setting", "ticketing_key".into())
        );
        assert_eq!(
            bad(with("nope", json!(1))),
            ("unknown_setting", "nope".into())
        );
        assert_eq!(bad(with("capacity", json!(9000))).0, "bad_value");
        assert_eq!(bad(with("capacity", json!(2.5))).0, "bad_value");
        assert_eq!(bad(with("theme", json!("noon"))).0, "bad_value");
        assert_eq!(bad(with("venue", json!("N"))).0, "bad_value");
        assert_eq!(bad(with("days", json!(["mon"]))).0, "bad_value");
        assert_eq!(
            bad(with("mail", json!({ "smtp_password": "x" }))),
            ("secret_setting", "mail.smtp_password".into())
        );
        let mut m = base();
        m.remove("capacity");
        assert_eq!(
            bad(Value::Object(m)),
            ("missing_setting", "capacity".into())
        );
        assert_eq!(bad(json!([1])).0, "not_an_object");
    }
}
