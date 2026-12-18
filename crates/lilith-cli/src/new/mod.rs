//! `lilith new <name>` (card B10-01): scaffold a product monorepo (PLAN section 4) into a
//! target dir. Idempotent: a re-run with the same inputs writes nothing; a differing
//! existing file is reported as a conflict, never overwritten. No secret placeholders:
//! config points at the vault. Output and exit codes follow `crate::contract`.

pub mod kit;
pub mod kit_brief;
pub mod kit_files;
pub mod kit_fill;
pub mod kit_skins;
pub mod libs;
pub mod link;
pub mod opts;
pub mod organs;
pub mod plugins;
pub mod profile;
pub mod render;
pub mod rig;
pub mod rules;
pub mod write;

use crate::contract::{emit, Exit, Fail};
use std::process::ExitCode;

pub const USAGE: &str = "usage: lilith new <name> [--profile cli|daemon|server|site|desktop|full] \
[--domain d] [--plugins a,b] [--skin s] [--kit artist] \
[--targets web,desktop] [--brief file.toml] [--dir path] [--lilith-path checkout | --lilith-git url --lilith-tag tag] [--json] [--yes] \
[--no-git]";

fn next_steps(o: &opts::Opts, r: &write::Report) -> Vec<String> {
    let mut n = Vec::new();
    if !r.conflict.is_empty() {
        n.push("review the conflicting files by hand; lilith never overwrites them".into());
    }
    n.push(format!("cd {} && just check && just test", r.dir));
    n.push("sign in with a passkey and enter keys in the admin panel (vault)".into());
    if o.targets.iter().any(|t| t == "desktop") {
        n.push("desktop: signing keys are generated and held by the owner".into());
    }
    for p in o
        .kit
        .as_deref()
        .and_then(kit::find)
        .map_or(&[][..], |k| k.off)
    {
        n.push(format!(
            "{p} ships off in this kit; `lilith add {p}` turns it on"
        ));
    }
    n.push("no remote was added; create a private hosted repo yourself if you want one".into());
    n
}

fn print_text(d: &serde_json::Value) {
    let list = |k: &str| d[k].as_array().cloned().unwrap_or_default();
    let s = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    for label in ["created", "unchanged", "conflict"] {
        for f in list(label) {
            println!("{label:9} {}", s(&f));
        }
    }
    if list("created").is_empty() && list("conflict").is_empty() {
        println!("unchanged: nothing to write in {}", s(&d["dir"]));
    }
    println!("git       {}", s(&d["git"]));
    for n in list("next") {
        println!("next: {}", s(&n));
    }
}

/// The checkout's Cargo.lock (DS-74 gap B): the first build resolves the versions lilith is
/// tested on, not the newest ones (which may need a newer rustc than the pinned toolchain).
fn lockfile(lilith: &std::path::Path) -> Option<render::File> {
    let text = std::fs::read_to_string(lilith.join("Cargo.lock")).ok()?;
    let path = write::KEEP[0];
    Some(render::File {
        path,
        text,
        exec: false,
    })
}

/// `args` are the words after `lilith new`.
pub fn main(args: &[String]) -> ExitCode {
    let json = args.iter().any(|a| a == "--json");
    emit("new", json, run(args), print_text)
}

fn run(args: &[String]) -> Result<serde_json::Value, Fail> {
    let o = opts::parse(args).map_err(|e| Fail::new(Exit::Usage, e).instruct(USAGE))?;
    let mut files = render::render(&o);
    kit::layer(&o, &mut files);
    kit_skins::layer(&o.skin, &o.organs, &mut files);
    rig::layer(&o.name, &o.organs, &mut files);
    files.extend(o.lilith.checkout().and_then(lockfile));
    let mut r = write::apply(&o.dir, &files, o.yes, o.git).map_err(|e| match e {
        write::Error::Guard(m) => Fail::new(Exit::Conflict, m),
        write::Error::NeedsYes(m) => Fail::new(Exit::NeedsHuman, m)
            .instruct("check the directory, then re-run with --yes to scaffold into it"),
        write::Error::Io(p, e) => Fail::new(Exit::Internal, format!("{}: {e}", p.display())),
    })?;
    r.next = next_steps(&o, &r);
    let data = serde_json::to_value(&r).map_err(|e| Fail::new(Exit::Internal, e.to_string()))?;
    if r.conflict.is_empty() {
        return Ok(data);
    }
    let n = r.conflict.len();
    Err(Fail::new(
        Exit::Conflict,
        format!("{n} file(s) differ; none overwritten"),
    )
    .instruct("review data.conflict by hand; lilith never overwrites them")
    .with_data(data))
}
