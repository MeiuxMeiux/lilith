//! `lilith cards new|check|status` (card X12-04) over `<dir>/docs/CARDS.md`. check fails
//! (exit 5) on a dependency cycle or two cards in one wave with overlapping owned paths;
//! status prints what scripts/status.sh prints. Both are read-only; only `new` writes.

mod check;
mod new;
mod parse;
mod spec;
mod status;

use spec::USAGE;
pub use spec::{CHECK, NEW, STATUS};

use crate::contract::{cmds::take_json, emit, Exit, Fail};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::ExitCode;

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let (sub, more) = rest
        .split_first()
        .map_or(("", &[][..]), |(s, m)| (s.as_str(), m));
    let id = match sub {
        "check" | "status" | "new" => format!("cards-{sub}"),
        _ => "cards-check".into(),
    };
    let r = flags(more).and_then(|(pos, f)| route(sub, &pos, &f));
    match sub {
        "status" => emit(&id, json, r, status::text),
        "check" => emit(&id, json, r, check_text),
        _ => emit(&id, json, r, |d| {
            println!("cards new: {} -> {}", d["id"], d["file"])
        }),
    }
}

/// (positionals, flag values by name).
type Parsed = (Vec<String>, std::collections::HashMap<String, String>);

fn flags(rest: &[String]) -> Result<Parsed, Fail> {
    let mut pos = Vec::new();
    let mut f = std::collections::HashMap::new();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if let Some(name) = ["--dir", "--depends", "--paths"].iter().find(|n| *n == a) {
            let v = it
                .next()
                .ok_or_else(|| bad(format!("{name} needs a value")))?;
            f.insert(name.to_string(), v.clone());
        } else if a.starts_with("--") {
            return Err(bad(format!("unknown flag {a}")));
        } else {
            pos.push(a.clone());
        }
    }
    Ok((pos, f))
}

fn bad(m: String) -> Fail {
    Fail::new(Exit::Usage, m).instruct(USAGE)
}

fn route(
    sub: &str,
    pos: &[String],
    f: &std::collections::HashMap<String, String>,
) -> Result<Value, Fail> {
    let dir = PathBuf::from(f.get("--dir").map_or(".", String::as_str));
    let file = dir.join("docs").join("CARDS.md");
    if sub == "new" {
        let [id, title] = pos else {
            return Err(bad("cards new takes <ID> <title>".into()));
        };
        let n = new::New {
            id: id.clone(),
            title: title.clone(),
            depends: f.get("--depends").cloned().unwrap_or_else(|| "none".into()),
            paths: f.get("--paths").cloned().unwrap_or_else(|| "TODO/".into()),
        };
        return new::run(&file, &n);
    }
    if !pos.is_empty() || f.contains_key("--depends") || f.contains_key("--paths") {
        return Err(bad(format!("unexpected arguments for cards {sub:?}")));
    }
    if sub != "check" && sub != "status" {
        return Err(bad(format!("unknown cards command {sub:?}")));
    }
    let text =
        std::fs::read_to_string(&file).map_err(|e| bad(format!("{}: {e}", file.display())))?;
    let all = parse::cards(&text);
    if sub == "status" {
        return status::run(&dir, &all);
    }
    let found = check::findings(&all);
    let list: Vec<Value> = found
        .iter()
        .map(|x| json!({"kind": x.kind, "cards": x.cards, "detail": x.detail}))
        .collect();
    let data = json!({"cards": all.len(), "findings": list});
    if found.is_empty() {
        return Ok(data);
    }
    Err(Fail::new(
        Exit::Guard,
        format!("cards check: {} problem(s)", found.len()),
    )
    .instruct("split overlapping paths across waves; break the dependency cycle")
    .with_data(data))
}

fn check_text(d: &Value) {
    for f in d["findings"].as_array().into_iter().flatten() {
        println!(
            "cards: {} {}",
            f["kind"].as_str().unwrap_or(""),
            f["detail"].as_str().unwrap_or("")
        );
    }
    if d["findings"].as_array().is_none_or(Vec::is_empty) {
        println!(
            "cards check: {} cards, no cycle, no same-wave overlap",
            d["cards"]
        );
    }
}
