//! Argument parsing and ratchet loading for `doctor web --lighthouse` (BETA-WEB-01).
//! Loopback only: Lighthouse drives a browser outside lilith-egress, so it may audit a local
//! server and nothing else.

use super::lighthouse::USAGE;
use crate::contract::{Exit, Fail};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub struct Opts {
    pub base: String,
    pub pages: Vec<String>,
    pub floor: u64,
    pub ratchet: Option<PathBuf>,
    pub write: bool,
}

fn usage(m: impl Into<String>) -> Fail {
    Fail::new(Exit::Usage, m).instruct(USAGE)
}

pub fn parse(rest: &[String]) -> Result<Opts, Fail> {
    let mut o = Opts {
        base: String::new(),
        pages: vec![],
        floor: 95,
        ratchet: None,
        write: false,
    };
    let mut it = rest.iter().filter(|a| *a != "--lighthouse");
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| usage(format!("{a} needs a value")))
        };
        match a.as_str() {
            "--page" => o.pages.push(val()?),
            "--floor" => o.floor = val()?.parse().map_err(|_| usage("--floor wants 0..100"))?,
            "--ratchet" => o.ratchet = Some(val()?.into()),
            "--ratchet-write" => o.write = true,
            s if o.base.is_empty() && !s.starts_with("--") => {
                o.base = s.trim_end_matches('/').into()
            }
            _ => return Err(usage(format!("unexpected {a:?}"))),
        }
    }
    let u = url::Url::parse(&o.base).map_err(|e| usage(format!("bad url {:?}: {e}", o.base)))?;
    let loopback = matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if !loopback || !matches!(u.scheme(), "http" | "https") {
        return Err(usage(
            "--lighthouse audits a local server only (127.0.0.1, localhost, ::1)",
        ));
    }
    if o.write && o.ratchet.is_none() {
        return Err(usage("--ratchet-write needs --ratchet F"));
    }
    if o.pages.is_empty() {
        o.pages.push("/".into());
    }
    Ok(o)
}

pub fn load(p: &Path) -> Result<Map<String, Value>, String> {
    if !p.exists() {
        return Ok(Map::new());
    }
    let t = std::fs::read_to_string(p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
    match serde_json::from_str(&t) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err(format!("{} is not a JSON object", p.display())),
    }
}
