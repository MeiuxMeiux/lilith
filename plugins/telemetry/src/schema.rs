//! The event schema (`events.schema.json`): every event a client may send, each prop
//! either an enum of short tokens or a bounded integer. No free text can be declared,
//! so none can be stored. [`Schema::check`] turns one event into canonical props JSON
//! (sorted keys) or a [`Reject`] reason.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The schema shipped with the plugin.
pub const BUILTIN: &str = include_str!("../events.schema.json");

/// One declared prop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Prop {
    /// One of a fixed list of tokens.
    Enum {
        #[serde(rename = "enum")]
        values: Vec<String>,
    },
    /// An integer in `min..=max`.
    Int { min: i64, max: i64 },
}

/// One declared event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    #[serde(default)]
    pub props: BTreeMap<String, Prop>,
}

/// The whole schema. Served verbatim (re-serialized) at `GET /p/telemetry/schema`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub version: u32,
    pub events: BTreeMap<String, Event>,
}

/// Why an event was dropped. Stored as the `reason` of a rejected counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    /// The event name is not declared.
    Undeclared,
    /// A prop is undeclared, outside its enum or range, or the wrong type.
    BadProp,
}

impl Reject {
    pub fn as_str(self) -> &'static str {
        match self {
            Reject::Undeclared => "undeclared",
            Reject::BadProp => "bad_prop",
        }
    }
}

/// Schema load errors.
#[derive(Debug, thiserror::Error)]
pub enum SchemaError {
    #[error("schema json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("schema: {0}")]
    Invalid(String),
}

/// Max distinct values in an enum and max span of an int range.
const MAX_ENUM: usize = 64;
const MAX_SPAN: i64 = 1_000_000;

fn token(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'))
}

impl Schema {
    /// The built-in schema; it is tested to parse.
    pub fn builtin() -> Self {
        Self::parse(BUILTIN).expect("built-in events.schema.json is valid")
    }

    /// Parse and validate a schema: names and enum values are short lowercase tokens,
    /// enums are non-empty and small, int ranges are bounded and ordered.
    pub fn parse(json: &str) -> Result<Self, SchemaError> {
        let s: Schema = serde_json::from_str(json)?;
        let bad = |m: String| Err(SchemaError::Invalid(m));
        for (name, ev) in &s.events {
            if !token(name) {
                return bad(format!("event name {name:?}"));
            }
            for (key, p) in &ev.props {
                if !token(key) {
                    return bad(format!("{name}: prop name {key:?}"));
                }
                match p {
                    Prop::Enum { values } => {
                        if values.is_empty() || values.len() > MAX_ENUM {
                            return bad(format!("{name}.{key}: enum needs 1..={MAX_ENUM} values"));
                        }
                        if let Some(v) = values.iter().find(|v| !token(v)) {
                            return bad(format!("{name}.{key}: enum value {v:?}"));
                        }
                    }
                    Prop::Int { min, max } => {
                        if min > max || max.saturating_sub(*min) > MAX_SPAN {
                            return bad(format!("{name}.{key}: int range {min}..={max}"));
                        }
                    }
                }
            }
        }
        Ok(s)
    }

    /// Check one event; `Ok` = canonical props JSON (sorted keys). Omitted props are
    /// allowed; an undeclared prop or a value outside its declaration rejects the event.
    pub fn check(&self, name: &str, props: &BTreeMap<String, Value>) -> Result<String, Reject> {
        let ev = self.events.get(name).ok_or(Reject::Undeclared)?;
        for (key, v) in props {
            let ok = match ev.props.get(key) {
                Some(Prop::Enum { values }) => {
                    v.as_str().is_some_and(|s| values.iter().any(|e| e == s))
                }
                Some(Prop::Int { min, max }) => {
                    v.as_i64().is_some_and(|n| (*min..=*max).contains(&n))
                }
                None => false,
            };
            if !ok {
                return Err(Reject::BadProp);
            }
        }
        serde_json::to_string(props).map_err(|_| Reject::BadProp)
    }
}
