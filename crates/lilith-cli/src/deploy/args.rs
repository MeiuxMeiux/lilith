//! Flag parsing for `lilith deploy *`: `--key value` pairs only, each known per verb.

use crate::contract::{Exit, Fail};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub struct Opts {
    vals: BTreeMap<String, String>,
    usage: &'static str,
}

/// Parse `rest` allowing only `known` flags (all take a value).
pub fn parse(rest: &[String], known: &[&str], usage: &'static str) -> Result<Opts, Fail> {
    let mut vals = BTreeMap::new();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if !known.contains(&a.as_str()) {
            return Err(Fail::new(Exit::Usage, format!("unexpected {a:?}")).instruct(usage));
        }
        let Some(v) = it.next() else {
            return Err(Fail::new(Exit::Usage, format!("{a} needs a value")).instruct(usage));
        };
        if vals.insert(a.clone(), v.clone()).is_some() {
            return Err(Fail::new(Exit::Usage, format!("{a} given twice")).instruct(usage));
        }
    }
    Ok(Opts { vals, usage })
}

impl Opts {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.vals.get(k).map(String::as_str)
    }

    pub fn need(&self, k: &str) -> Result<&str, Fail> {
        self.get(k)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Fail::new(Exit::Usage, format!("{k} is required")).instruct(self.usage))
    }

    pub fn path(&self, k: &str) -> Result<PathBuf, Fail> {
        self.need(k).map(PathBuf::from)
    }

    pub fn int(&self, k: &str) -> Result<Option<u32>, Fail> {
        self.get(k)
            .map(|v| {
                v.parse::<u32>().map_err(|_| {
                    Fail::new(Exit::Usage, format!("{k} wants a number, got {v:?}"))
                        .instruct(self.usage)
                })
            })
            .transpose()
    }
}
