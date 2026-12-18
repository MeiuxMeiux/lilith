//! Flag parsing for the spend commands: positionals plus the flags each command allows.

use crate::contract::{Exit, Fail};
use lilith_ledger::prices::Prices;
use std::path::PathBuf;

/// Parsed words after the command path (`--json` already removed).
#[derive(Debug, Default)]
pub struct Opts {
    pub pos: Vec<String>,
    pub config: Option<PathBuf>,
    pub prices: Option<PathBuf>,
    pub scope: Option<String>,
    pub ttl: Option<u64>,
    pub actual: Option<u64>,
    pub run: Option<String>,
    pub size: Option<u64>,
}

/// Parse `rest`, accepting only `allowed` flags and exactly `npos` positionals.
pub fn parse(rest: &[String], allowed: &[&str], npos: usize, usage: &str) -> Result<Opts, Fail> {
    let bad = |m: String| Fail::new(Exit::Usage, m).instruct(usage);
    let mut o = Opts::default();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            o.pos.push(a.clone());
            continue;
        }
        if !allowed.contains(&a.as_str()) {
            return Err(bad(format!("unknown flag {a:?}")));
        }
        let v = it
            .next()
            .ok_or_else(|| bad(format!("{a} needs a value")))?
            .clone();
        match a.as_str() {
            "--config" => o.config = Some(v.into()),
            "--prices" => o.prices = Some(v.into()),
            "--scope" => o.scope = Some(v),
            "--run" => o.run = Some(v),
            "--ttl" => o.ttl = Some(int(a, &v).map_err(bad)?),
            "--actual" => o.actual = Some(int(a, &v).map_err(bad)?),
            "--size" => o.size = Some(int(a, &v).map_err(bad)?),
            _ => return Err(bad(format!("unknown flag {a:?}"))),
        }
    }
    if o.pos.len() != npos {
        return Err(bad(format!("expected {npos} argument(s), got {:?}", o.pos)));
    }
    Ok(o)
}

/// A non-negative integer argument named `what`.
pub fn int(what: &str, v: &str) -> Result<u64, String> {
    v.parse::<u64>()
        .map_err(|_| format!("{what}: {v:?} is not a whole number"))
}

/// A positive quantity.
pub fn qty(what: &str, v: &str, usage: &str) -> Result<u64, Fail> {
    match int(what, v) {
        Ok(0) => Err(Fail::new(Exit::Usage, format!("{what} must be at least 1"))),
        Ok(n) => Ok(n),
        Err(m) => Err(Fail::new(Exit::Usage, m)),
    }
    .map_err(|f| f.instruct(usage))
}

/// A budget scope or run id: 1..=64 chars of `[A-Za-z0-9._:-]`.
pub fn word(what: &str, v: Option<String>, usage: &str) -> Result<String, Fail> {
    let ok = |s: &String| {
        (1..=64).contains(&s.len())
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
    };
    match v {
        Some(s) if ok(&s) => Ok(s),
        Some(s) => Err(Fail::new(Exit::Usage, format!("bad {what} {s:?}")).instruct(usage)),
        None => Err(Fail::new(Exit::Usage, format!("{what} is required")).instruct(usage)),
    }
}

/// The price table: the built-in one, or `--prices <file>` validated the same way.
pub fn prices(o: &Opts) -> Result<Prices, Fail> {
    let Some(p) = &o.prices else {
        return Ok(Prices::builtin());
    };
    let text = std::fs::read_to_string(p)
        .map_err(|e| Fail::new(Exit::Usage, format!("{}: {e}", p.display())))?;
    Prices::parse(&text).map_err(|e| {
        Fail::new(Exit::Usage, format!("{}: {e}", p.display()))
            .instruct("prices are integer micro-dollars per unit, every known key once")
    })
}
