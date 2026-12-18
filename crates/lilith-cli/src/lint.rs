//! `lilith lint prose <file> [--kind article]`: Momus prose lint. Prints each hit
//! (line:col, rule, group, weight, excerpt) and the verdict. Reports only; never edits.
//! Exit 0 clean or light, 1 heavy, 2 bad input (usage, unknown kind, unreadable file).

use lilith_momus::{lint, thresholds, verdict, Kind, Verdict};
use std::process::ExitCode;

const USAGE: &str = "usage: lilith lint prose <file> [--kind article|news|email|comment|doc]";

pub fn main(args: &[String]) -> ExitCode {
    match run(args) {
        Ok(Verdict::Heavy) => ExitCode::from(1),
        Ok(_) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("lilith lint: {msg}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<Verdict, String> {
    let (file, kind) = parse(args)?;
    let bytes = std::fs::read(&file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{file} is not UTF-8 text"))?;
    let report = lint(&text, kind);
    for h in &report.hits {
        let (line, col) = line_col(&text, h.span.start);
        let excerpt: String = text[h.span.clone()].chars().take(60).collect();
        let excerpt = excerpt.replace('\n', " ");
        println!(
            "{file}:{line}:{col}  {}  [{}]  +{}  \"{excerpt}\"",
            h.rule, h.group, h.weight
        );
    }
    let v = verdict(&report, &thresholds(kind));
    println!(
        "kind {}  words {}  hits {}  weight {}  density {:.1}/1k  verdict {}",
        kind.name(),
        report.words,
        report.hits.len(),
        report.weight,
        report.density,
        v.name()
    );
    Ok(v)
}

fn parse(args: &[String]) -> Result<(String, Kind), String> {
    let mut it = args.iter();
    match it.next().map(String::as_str) {
        Some("prose") => {}
        Some(other) => return Err(format!("unknown lint target {other:?}")),
        None => return Err("missing lint target".into()),
    }
    let mut file = None;
    let mut kind = Kind::Article;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--kind" => {
                let k = it.next().ok_or("--kind needs a value")?;
                kind = k.parse()?;
            }
            f if f.starts_with('-') => return Err(format!("unknown flag {f:?}")),
            f if file.is_none() => file = Some(f.to_string()),
            f => return Err(format!("unexpected argument {f:?}")),
        }
    }
    Ok((file.ok_or("missing <file>")?, kind))
}

/// 1-based line and column (in characters) of byte offset `at`.
fn line_col(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, col)
}
