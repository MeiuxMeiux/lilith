//! The one price table (card W5-06): integer micro-dollars per unit, keyed `source.item`.
//! The default is `prices.toml`, compiled in; an override file goes through the same
//! validation. Only a tiny TOML subset is read (`[source]` headers, `item = <int>` lines,
//! `#` comments), so floats, negatives, unknown or missing keys are typed errors.

use std::collections::BTreeMap;

/// The compiled-in table text.
pub const DEFAULT_PRICES: &str = include_str!("../prices.toml");

/// Every key a table must price, exactly once.
pub const KNOWN_ITEMS: &[&str] = &[
    "art.image_512",
    "art.image_1024",
    "art.image_2048",
    "ci.linux_minute",
    "mail.send_1k",
    "sms.segment",
    "sms.brand_once",
    "sms.campaign_once",
    "sms.campaign_month",
    "sms.number_month",
    "storage.op_1k",
];

/// Why a price table or a quote was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PriceError {
    #[error("line {line}: unknown price key {key:?}")]
    Unknown { line: usize, key: String },
    #[error("line {line}: {key} is a float; prices are integer micro-dollars")]
    Float { line: usize, key: String },
    #[error("line {line}: {key} is negative")]
    Negative { line: usize, key: String },
    #[error("line {line}: {key} is priced twice")]
    Duplicate { line: usize, key: String },
    #[error("line {line}: cannot read {text:?}")]
    Syntax { line: usize, text: String },
    #[error("price table is missing {0}")]
    Missing(String),
    #[error("no price for {0:?}")]
    NoSuchItem(String),
    #[error("{qty} x {key} overflows")]
    Overflow { key: String, qty: u64 },
}

/// A validated price table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prices(BTreeMap<String, u64>);

impl Prices {
    /// The compiled-in table (validated by the test below).
    pub fn builtin() -> Self {
        Self::parse(DEFAULT_PRICES).expect("prices.toml is valid")
    }

    /// Parse and validate a table.
    pub fn parse(text: &str) -> Result<Self, PriceError> {
        let mut map = BTreeMap::new();
        let mut section: Option<String> = None;
        for (i, raw) in text.lines().enumerate() {
            let line = i + 1;
            let l = raw.split('#').next().unwrap_or("").trim();
            if l.is_empty() {
                continue;
            }
            let syntax = || PriceError::Syntax {
                line,
                text: raw.into(),
            };
            if let Some(name) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = Some(name.trim().to_string());
                continue;
            }
            let (k, v) = l.split_once('=').ok_or_else(syntax)?;
            let key = match &section {
                Some(s) => format!("{s}.{}", k.trim()),
                None => k.trim().to_string(),
            };
            if !KNOWN_ITEMS.contains(&key.as_str()) {
                return Err(PriceError::Unknown { line, key });
            }
            let v = v.trim().replace('_', "");
            if v.starts_with('-') {
                return Err(PriceError::Negative { line, key });
            }
            if v.contains(['.', 'e', 'E']) {
                return Err(PriceError::Float { line, key });
            }
            let micros = v
                .trim_start_matches('+')
                .parse::<u64>()
                .map_err(|_| syntax())?;
            if i64::try_from(micros).is_err() {
                return Err(syntax());
            }
            if map.insert(key.clone(), micros).is_some() {
                return Err(PriceError::Duplicate { line, key });
            }
        }
        if let Some(k) = KNOWN_ITEMS.iter().find(|k| !map.contains_key(**k)) {
            return Err(PriceError::Missing((*k).into()));
        }
        Ok(Self(map))
    }

    /// Micro-dollars for one unit of `key`.
    pub fn unit(&self, key: &str) -> Result<u64, PriceError> {
        self.0
            .get(key)
            .copied()
            .ok_or_else(|| PriceError::NoSuchItem(key.into()))
    }

    /// Micro-dollars for `qty` units of `key` (checked).
    pub fn quote(&self, key: &str, qty: u64) -> Result<u64, PriceError> {
        let unit = self.unit(key)?;
        unit.checked_mul(qty)
            .filter(|m| i64::try_from(*m).is_ok())
            .ok_or(PriceError::Overflow {
                key: key.into(),
                qty,
            })
    }

    /// Every (key, unit micros), sorted by key.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u64)> {
        self.0.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_is_valid_and_bad_tables_are_typed() {
        assert_eq!(Prices::builtin().quote("art.image_1024", 3), Ok(120_000));
        let base = DEFAULT_PRICES.replace("op_1k = 5_000", "");
        let with = |v: &str| Prices::parse(&format!("{base}\nop_1k = {v}"));
        assert!(matches!(with("1.5"), Err(PriceError::Float { .. })));
        assert!(matches!(with("-3"), Err(PriceError::Negative { .. })));
        assert!(matches!(with("x"), Err(PriceError::Syntax { .. })));
        assert!(with("7").is_ok());
        assert!(matches!(Prices::parse(&base), Err(PriceError::Missing(_))));
        let unk = Prices::parse(&format!("{DEFAULT_PRICES}\nvideo_1m = 1"));
        assert!(matches!(unk, Err(PriceError::Unknown { .. })));
    }
}
