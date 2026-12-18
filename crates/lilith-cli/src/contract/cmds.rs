//! Small commands routed through the contract: help, version, plugin new, and the
//! unknown-command answer. `lilith new` lives in `crate::new`.

use super::spec::{Cmd, JSON};
use super::{emit, spec, Exit, Fail};
use crate::plugin_new;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::ExitCode;

pub const USAGE: &str = "usage: lilith <command> [--json]\n  lilith help [--json|--contract]\n  \
lilith version\n  lilith doctor [--config F]\n  lilith doctor selftest [--config F]\n  lilith doctor bundle [--config F] [--out D]\n  lilith doctor web <url> [--skin F] [--budget F] [--ratchet F]\n  lilith dev [--dir D] [--dry-run]\n  lilith deploy plan|preflight|ship|back|prove ...\n  lilith plugin new <id> [dir]\n  lilith new <name> [flags]\n  \
lilith add <plugin> [--dir D]\n  lilith register <domain> [--ip A] [--parent Z] [--write]\n  lilith ravens probe <host> [--ip A]\n  lilith remove <plugin> [--dir D]\n  \
lilith lint prose <file> [--kind K]\n  lilith guide lint|build [--dir D] [--out O]\n  \
lilith spend status|reserve|settle|release|ci ...\n  lilith art quote <n> [--size N]\n\
Exit codes and schemas: lilith help --json";

/// Split `--json` out of `args`; returns (json, rest).
pub fn take_json(args: &[String]) -> (bool, Vec<String>) {
    let json = args.iter().any(|a| a == "--json");
    (
        json,
        args.iter().filter(|a| *a != "--json").cloned().collect(),
    )
}

fn usage(extra: &[String], usage: &str) -> Result<Value, Fail> {
    Err(Fail::new(Exit::Usage, format!("unexpected {extra:?}")).instruct(usage))
}

pub fn help(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    if rest == ["--contract"] {
        for l in spec::lines() {
            println!("{l}");
        }
        return ExitCode::SUCCESS;
    }
    let r = if rest.is_empty() {
        Ok(spec::tree())
    } else {
        usage(&rest, "lilith help [--json|--contract]")
    };
    emit("help", json, r, |_| println!("{USAGE}"))
}

pub fn version(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = if rest.is_empty() {
        Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "plugin_api": lilith_kernel::PLUGIN_API,
        }))
    } else {
        usage(&rest, "lilith version [--json]")
    };
    emit("version", json, r, |d| {
        println!(
            "lilith {} (plugin api {})",
            d["version"].as_str().unwrap_or(""),
            d["plugin_api"]
        );
    })
}

/// `args` are the words after `lilith plugin`.
pub fn plugin(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let parsed = match rest.as_slice() {
        [verb, id] if verb == "new" => Some((id.clone(), PathBuf::from("plugins").join(id))),
        [verb, id, dir] if verb == "new" => Some((id.clone(), PathBuf::from(dir))),
        _ => None,
    };
    let r = match parsed {
        None => usage(&rest, "lilith plugin new <id> [dir] [--json]"),
        Some((id, dir)) => plugin_new::scaffold(&id, &dir)
            .map(|files| {
                let files: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
                json!({
                    "id": id,
                    "dir": dir.display().to_string(),
                    "created": files,
                    "next": [format!("add the crate to the workspace members, then `cargo test -p {id}`")],
                })
            })
            .map_err(|e| {
                let exit = match e {
                    plugin_new::Error::BadId(_) => Exit::Usage,
                    plugin_new::Error::Exists(_) => Exit::Conflict,
                    plugin_new::Error::Io(..) => Exit::Internal,
                };
                Fail::new(exit, e.to_string())
            }),
    };
    emit("plugin-new", json, r, |d| {
        for f in d["created"].as_array().into_iter().flatten() {
            println!("created {}", f.as_str().unwrap_or(""));
        }
        for n in d["next"].as_array().into_iter().flatten() {
            println!("next: {}", n.as_str().unwrap_or(""));
        }
    })
}

/// Unknown or missing command: usage error under the help schema.
pub fn unknown(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let what = rest.first().map_or("missing command".into(), |c| {
        format!("unknown command {c:?}")
    });
    let r = Err(Fail::new(Exit::Usage, what).instruct("lilith help --json"));
    emit("help", json, r, |_| {});
    if !json {
        eprintln!("{USAGE}");
    }
    ExitCode::from(Exit::Usage.code())
}

pub const HELP: Cmd = Cmd {
    id: "help",
    path: &["help"],
    version: 2,
    summary: "the command tree, exit codes and schema ids",
    args: &[],
    flags: &[
        ("--contract", "bool", "flat contract lines for the detector"),
        JSON,
    ],
    exits: &[Exit::Ok, Exit::Usage],
};

pub const VERSION: Cmd = Cmd {
    id: "version",
    path: &["version"],
    version: 2,
    summary: "cli and plugin api versions",
    args: &[],
    flags: &[JSON],
    exits: &[Exit::Ok, Exit::Usage],
};

pub const PLUGIN_NEW: Cmd = Cmd {
    id: "plugin-new",
    path: &["plugin", "new"],
    version: 2,
    summary: "scaffold a plugin crate into a new directory",
    args: &[("id", "string", true), ("dir", "path", false)],
    flags: &[JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::Conflict, Exit::Internal],
};
