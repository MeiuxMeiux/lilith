//! `lilith cards status`: the same rule and output as scripts/status.sh. A card is done when
//! a commit subject starts with its id, or when the alias commit status.sh maps it to is an
//! ancestor of HEAD. Reads git only (`git log`, `git merge-base`); writes nothing.

use super::parse::Card;
use crate::contract::{Exit, Fail};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

pub fn run(dir: &Path, all: &[Card]) -> Result<Value, Fail> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["log", "--format=%s"])
        .output()
        .map_err(|e| Fail::new(Exit::Internal, format!("git: {e}")))?;
    if !out.status.success() {
        return Err(Fail::new(
            Exit::Usage,
            format!("{}: not a git repo with commits", dir.display()),
        )
        .instruct("run inside the repo, or pass --dir <repo root>"));
    }
    let done_ids: HashSet<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(lead_id)
        .collect();
    let alias = aliases(dir);
    let is_done = |id: &str| {
        done_ids.contains(id)
            || alias.get(id).is_some_and(|h| {
                Command::new("git")
                    .arg("-C")
                    .arg(dir)
                    .args(["merge-base", "--is-ancestor", h, "HEAD"])
                    .output()
                    .is_ok_and(|o| o.status.success())
            })
    };
    let mut cards = Vec::new();
    let mut waves: Vec<Value> = Vec::new();
    let mut ndone = 0;
    for c in all {
        let d = is_done(&c.id);
        ndone += usize::from(d);
        cards.push(json!({"id": c.id, "title": c.title, "done": d}));
        let new_wave = waves.last().is_none_or(|w| w["wave"] != c.wave.as_str());
        if new_wave {
            waves.push(json!({"wave": c.wave, "done": 0, "total": 0}));
        }
        if let Some(w) = waves.last_mut() {
            w["total"] = json!(w["total"].as_u64().unwrap_or(0) + 1);
            w["done"] = json!(w["done"].as_u64().unwrap_or(0) + u64::from(d));
        }
    }
    Ok(json!({"cards": cards, "waves": waves, "done": ndone, "total": all.len()}))
}

/// The `^[A-Z][0-9]+-[0-9]+` prefix of a subject (status.sh's `grep -oE`).
fn lead_id(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if !b.first()?.is_ascii_uppercase() {
        return None;
    }
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let n1 = digits(1);
    if n1 == 0 || b.get(1 + n1) != Some(&b'-') {
        return None;
    }
    let n2 = digits(2 + n1);
    (n2 > 0).then(|| s[..2 + n1 + n2].to_string())
}

/// `declare -A alias=([ID]=hash ...)` from <dir>/scripts/status.sh, so both agree on the
/// commits that shipped without their id. Missing script = no aliases.
fn aliases(dir: &Path) -> HashMap<String, String> {
    let text = std::fs::read_to_string(dir.join("scripts/status.sh")).unwrap_or_default();
    let Some(line) = text.lines().find(|l| l.starts_with("declare -A alias=(")) else {
        return HashMap::new();
    };
    line.split('[')
        .skip(1)
        .filter_map(|p| {
            let (id, rest) = p.split_once("]=")?;
            let h: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
            (!h.is_empty()).then(|| (id.to_string(), h))
        })
        .collect()
}

/// status.sh's exact text: a line per card, one per wave, then `done N / TOTAL`.
pub fn text(d: &Value) {
    let mut cards = d["cards"].as_array().into_iter().flatten();
    for w in d["waves"].as_array().into_iter().flatten() {
        for _ in 0..w["total"].as_u64().unwrap_or(0) {
            if let Some(c) = cards.next() {
                let mark = if c["done"] == true { "done" } else { "open" };
                let (id, t) = (c["id"].as_str().unwrap_or(""), c["title"].as_str());
                match t.filter(|t| !t.is_empty()) {
                    Some(t) => println!("{mark}  {id} {t}"),
                    None => println!("{mark}  {id}"),
                }
            }
        }
        let wave = w["wave"].as_str().unwrap_or("");
        if wave.is_empty() {
            continue; // cards above the first wave heading: status.sh prints no wave line
        }
        println!("wave: {wave}  {} / {}", w["done"], w["total"]);
    }
    println!("done {} / {}", d["done"], d["total"]);
}
