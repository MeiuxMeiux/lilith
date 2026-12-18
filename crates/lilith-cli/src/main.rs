//! `lilith`: the launch pad CLI. Every command answers `--json` with the versioned
//! envelope and exits with a stable code; both are defined once in `contract`.

mod addrm;
mod audit;
mod cards;
mod contract;
mod deploy;
mod dev;
mod doctor;
mod export_support;
mod guide;
mod kit_check;
mod lint;
mod new;
mod plugin_new;
mod register;
mod relink;
mod spend;

use contract::cmds;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("version" | "--version") => cmds::version(rest),
        Some("help" | "--help" | "-h") => cmds::help(rest),
        Some("log-sample") => lilith_kernel::log::print_sample(),
        Some("audit") => audit::main(rest),
        Some("cards") => cards::main(rest),
        Some("doctor") => doctor::main(rest),
        Some("deploy") => deploy::main(rest),
        Some("dev") => dev::main(rest),
        Some("export") => export_support::main(rest),
        Some("guide") => guide::main(rest),
        Some("kit") => kit_check::main(rest),
        Some("lint") => lint::main(rest),
        Some("new") => new::main(rest),
        Some("plugin") => cmds::plugin(rest),
        Some("register") => register::main(rest),
        Some("relink") => relink::main(rest),
        Some("ravens") => register::ravens(rest),
        Some("add") => addrm::main(rest, true),
        Some("remove") => addrm::main(rest, false),
        Some(c @ ("spend" | "art")) => spend::main(c, rest),
        _ => cmds::unknown(&args),
    }
}
