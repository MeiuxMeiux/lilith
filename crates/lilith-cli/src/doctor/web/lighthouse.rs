//! `lilith doctor web --lighthouse <loopback-url>` (BETA-WEB-01): one mobile Lighthouse run
//! per `--page` (one at a time, see lighthouse_run.rs), the 4 category scores checked against
//! `--floor` (default 95) and a per-page ratchet file (`docs/budgets/lighthouse.json`):
//! `{"/path": {"performance": N, ..}}`, any drop fails; `--ratchet-write` records via disk::store.

use super::disk::store;
use super::lighthouse_opts::{load, parse, Opts};
use super::lighthouse_run;
use crate::contract::emit;
use crate::doctor::{result, Check};
use serde_json::{Map, Value};

use std::process::ExitCode;

pub const USAGE: &str = "lilith doctor web --lighthouse <http://127.0.0.1:PORT> [--page /p].. \
[--floor N] [--ratchet F [--ratchet-write]] [--json]";
pub const CATS: [&str; 4] = ["performance", "accessibility", "best-practices", "seo"];

/// Category scores 0..=100 in CATS order, from a Lighthouse JSON report.
pub fn scores(report: &Value) -> Result<[u64; 4], String> {
    let mut out = [0; 4];
    for (i, c) in CATS.iter().enumerate() {
        let s = report["categories"][c]["score"].as_f64();
        out[i] = s
            .map(|s| (s * 100.0).round() as u64)
            .ok_or(format!("no {c} score"))?;
    }
    Ok(out)
}

/// Problems for one page: under the floor, or below the stored ratchet.
pub fn judge(s: [u64; 4], floor: u64, stored: Option<&Value>) -> Vec<String> {
    let mut bad = Vec::new();
    for (i, c) in CATS.iter().enumerate() {
        if s[i] < floor {
            bad.push(format!("{c} {} < floor {floor}", s[i]));
        }
        if let Some(r) = stored.and_then(|v| v[c].as_u64()).filter(|r| s[i] < *r) {
            bad.push(format!("{c} {} < ratchet {r}", s[i]));
        }
    }
    bad
}

fn fmt(s: [u64; 4]) -> String {
    let v: Vec<String> = CATS
        .iter()
        .zip(s)
        .map(|(c, n)| format!("{c} {n}"))
        .collect();
    v.join(", ")
}

pub fn check_page(page: &str, s: [u64; 4], floor: u64, stored: Option<&Value>) -> Check {
    let id = format!("lighthouse {page}");
    match judge(s, floor, stored) {
        b if b.is_empty() => Check::pass(&id, format!("mobile: {}", fmt(s))),
        b => Check::fail(
            &id,
            b.join("; "),
            "fix the page (fixtures/skin/render), then rerun",
        ),
    }
}

fn run(o: &Opts) -> Vec<Check> {
    let mut map = match o.ratchet.as_deref().map(load).transpose() {
        Ok(m) => m.unwrap_or_default(),
        Err(e) => return vec![Check::fail("lighthouse ratchet", e, "fix or move the file")],
    };
    let mut out = Vec::new();
    for page in &o.pages {
        let url = format!("{}{page}", o.base);
        match lighthouse_run::audit(&url).and_then(|r| scores(&r)) {
            Err(e) => out.push(Check::fail(
                &format!("lighthouse {page}"),
                e,
                lighthouse_run::FIX,
            )),
            Ok(s) => {
                out.push(check_page(page, s, o.floor, map.get(page)));
                let rec: Map<String, Value> = CATS
                    .iter()
                    .zip(s)
                    .map(|(c, n)| (c.to_string(), n.into()))
                    .collect();
                map.insert(page.clone(), Value::Object(rec));
            }
        }
    }
    if let (true, Some(p)) = (o.write, o.ratchet.as_deref()) {
        let text = serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_default() + "\n";
        out.push(match store(p, &text) {
            Ok(b) => Check::pass(
                "lighthouse ratchet",
                format!("recorded in {} (old: {b:?})", p.display()),
            ),
            Err(e) => Check::fail(
                "lighthouse ratchet",
                format!("{}: {e}", p.display()),
                "check the path",
            ),
        });
    }
    out
}

/// `args` are the words after `lilith doctor web` (they contain `--lighthouse`).
pub fn main(json: bool, rest: &[String]) -> ExitCode {
    emit(
        "doctor",
        json,
        parse(rest).and_then(|o| result(&run(&o))),
        crate::doctor::human::print,
    )
}

#[cfg(test)]
#[path = "lighthouse_tests.rs"]
mod tests;
