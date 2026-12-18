//! `lilith add <plugin>` / `lilith remove <plugin>` (card B10-02): edit the product's
//! lilith.toml plugin list, the server crate's cargo features and its generated PLUGINS
//! const. remove only disables: data, tables, plugin dirs and migrations stay on disk
//! and are listed. Every file is validated before any is written; each write keeps a .bak.

mod disk;
mod edit;
#[cfg(test)]
mod edit_tests;
mod organ;
mod spec;

pub use spec::{ADD, REMOVE};

use crate::contract::{cmds::take_json, emit, Exit, Fail};
use crate::new::{organs, plugins};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn parse(rest: &[String], usage: &str) -> Result<(String, PathBuf), Fail> {
    let bad = |a: &str| Fail::new(Exit::Usage, format!("unexpected {a:?}")).instruct(usage);
    let (mut id, mut dir, mut it) = (None, PathBuf::from("."), rest.iter());
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => dir = it.next().map(PathBuf::from).ok_or_else(|| bad(a))?,
            _ if a.starts_with('-') || id.is_some() => return Err(bad(a)),
            _ => id = Some(a.clone()),
        }
    }
    let id = id.ok_or_else(|| Fail::new(Exit::Usage, "missing plugin").instruct(usage))?;
    if !plugins::known(&id) && organs::get(&id).is_none() {
        let msg = format!(
            "unknown plugin or organ {id:?}; plugins: {}; organs: {}",
            plugins::list(),
            organs::ids().join(", ")
        );
        return Err(Fail::new(Exit::Usage, msg).instruct(usage));
    }
    Ok((id, dir))
}

fn guard(msg: impl Into<String>) -> Fail {
    Fail::new(Exit::Guard, msg).instruct("fix the file by hand (or commit it); nothing was written")
}

fn read(dir: &Path, rel: &str) -> Result<String, Fail> {
    std::fs::read_to_string(dir.join(rel)).map_err(|e| guard(format!("cannot read {rel}: {e}")))
}

fn run(id: &str, dir: &Path, on: bool) -> Result<Value, Fail> {
    let shape = |e: edit::Shape| guard(e.0);
    let toml = read(dir, "lilith.toml")?;
    let server = edit::rel_path(&toml, "server", "apps/server").map_err(shape)?;
    let data_dir = edit::rel_path(&toml, "data", "data").map_err(shape)?;
    let (cargo, main) = (
        format!("{server}/Cargo.toml"),
        format!("{server}/src/main.rs"),
    );
    if let Some(why) = disk::dirty(dir, &["lilith.toml", &cargo, &main]) {
        return Err(guard(format!("refusing a dirty product: {why}")));
    }
    if !dir.join(&cargo).is_file() {
        return Err(guard(format!(
            "{cargo} is absent: plugins live in the server organ"
        ))
        .instruct("run `lilith add server` first, then add the plugin"));
    }
    let old_cargo = read(dir, &cargo)?;
    let ids = plugins::targets(id, on);
    let (new_toml, new_cargo, enabled) = edit::all(&toml, &old_cargo, &ids, on).map_err(shape)?;
    if let Some(why) = plugins::needed_by(id, &enabled) {
        return Err(Fail::new(Exit::Usage, why));
    }
    let mut plan = vec![
        ("lilith.toml", toml, new_toml),
        (&cargo, old_cargo, new_cargo),
    ];
    let mut notes = Vec::new();
    match std::fs::read_to_string(dir.join(&main)).ok() {
        Some(m) => match edit::main_rs(&m, &enabled) {
            Some(n) => plan.push((&main, m, n)),
            None => notes.push(format!("{main}: no generated PLUGINS const; left as is")),
        },
        None => notes.push(format!("{main}: absent; left as is")),
    }
    plan.retain(|(_, old, new)| old != new);
    if plan.is_empty() {
        let state = if on {
            "already enabled"
        } else {
            "already absent"
        };
        notes.push(format!("{id} {state}; nothing changed"));
    }
    let (mut changed, mut backups) = (Vec::new(), Vec::new());
    for (rel, _, new) in &plan {
        let bak = disk::replace(&dir.join(rel), new)
            .map_err(|e| Fail::new(Exit::Internal, format!("writing {rel}: {e}")))?;
        changed.push(rel.to_string());
        backups.push(bak.strip_prefix(dir).unwrap_or(&bak).display().to_string());
    }
    let mut d = json!({
        "plugin": id, "action": if on { "add" } else { "remove" },
        "dir": dir.display().to_string(), "enabled": enabled,
        "changed": changed, "backups": backups, "notes": notes,
    });
    if !on {
        d["stays"] = json!(disk::stays(dir, id, &data_dir));
        d["kept"] = json!("data, tables and migration files are never deleted by remove");
    }
    Ok(d)
}

fn strs(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// `args` are the words after `lilith add` (`on`) or `lilith remove`.
pub fn main(args: &[String], on: bool) -> ExitCode {
    let (json, rest) = take_json(args);
    let cmd = if on { "add" } else { "remove" };
    let usage = format!("lilith {cmd} <plugin|organ> [--dir <product>] [--json]");
    let r = parse(&rest, &usage).and_then(|(id, dir)| match organs::get(&id) {
        Some(_) if on => organ::run(&id, &dir),
        Some(_) => Err(Fail::new(
            Exit::Usage,
            format!("organs are not removed by lilith; {id} stays (remove its files by hand)"),
        )),
        _ => run(&id, &dir, on),
    });
    emit(cmd, json, r, |d| {
        for f in strs(&d["created"]) {
            println!("created {f}");
        }
        for (f, b) in strs(&d["changed"]).zip(strs(&d["backups"])) {
            println!("changed {f} (backup {b})");
        }
        println!(
            "enabled: {}",
            strs(&d["enabled"]).collect::<Vec<_>>().join(", ")
        );
        for p in strs(&d["stays"]) {
            println!("stays on disk: {p}");
        }
        for n in strs(&d["notes"]).chain(d["kept"].as_str()) {
            println!("note: {n}");
        }
    })
}
