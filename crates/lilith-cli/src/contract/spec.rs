//! The command tree: the single source for `lilith help --json` and `--contract` (lines that
//! `scripts/clicontract.sh` diffs). Adding a command, flag or exit code is allowed; removing or
//! retyping one is a break: bump its `version` (exit table: `CONTRACT_VERSION`), see notes/cli.md.
use super::{Exit, CONTRACT_VERSION, EXITS};
use serde_json::{json, Value};

/// Positional argument: name, type, required.
pub type Arg = (&'static str, &'static str, bool);
/// Flag: name, value type (`bool` = no value), help.
pub type Flag = (&'static str, &'static str, &'static str);

pub struct Cmd {
    /// Schema id part: `lilith.cli/<id>@<version>`.
    pub id: &'static str,
    /// Words typed after `lilith`.
    pub path: &'static [&'static str],
    pub version: u32,
    pub summary: &'static str,
    pub args: &'static [Arg],
    pub flags: &'static [Flag],
    pub exits: &'static [Exit],
}

pub const JSON: Flag = ("--json", "bool", "print the versioned JSON envelope");
use Exit::{Conflict, Heavy, Internal, NeedsHuman, Ok, Usage};

pub const COMMANDS: &[Cmd] = &[
    crate::spend::spec::ART_QUOTE,
    crate::addrm::ADD,
    crate::audit::VERIFY,
    crate::cards::CHECK,
    crate::cards::NEW,
    crate::cards::STATUS,
    crate::deploy::spec::BACK,
    crate::deploy::spec::PLAN,
    crate::deploy::spec::PREFLIGHT,
    crate::deploy::spec::PROVE,
    crate::deploy::spec::SHIP,
    crate::dev::CMD,
    crate::export_support::SUPPORT,
    crate::doctor::CMD,
    crate::guide::BUILD,
    crate::guide::LINT,
    crate::kit_check::CHECK,
    super::cmds::HELP,
    Cmd {
        id: "lint-prose",
        path: &["lint", "prose"],
        version: 1,
        summary: "prose lint report; exit 1 when the verdict is heavy",
        args: &[("file", "path", true)],
        flags: &[("--kind", "string", "article|news|email|comment|doc")],
        exits: &[Ok, Heavy, Usage],
    },
    Cmd {
        id: "new",
        path: &["new"],
        version: 2,
        summary: "scaffold a product monorepo; never overwrites",
        args: &[("name", "string", true)],
        flags: &[
            ("--brief", "path", "toml file with inputs; flags win"),
            ("--dir", "path", "target directory (default: <name>)"),
            ("--domain", "string", "product domain"),
            JSON,
            ("--kit", "string", "site content kit: artist"),
            ("--no-git", "bool", "skip the local git init"),
            ("--plugins", "list", "comma list of plugins"),
            (
                "--profile",
                "string",
                "cli|daemon|server|site|desktop|full (default site)",
            ),
            ("--skin", "string", "skin id"),
            ("--targets", "list", "comma list: web,desktop"),
            ("--yes", "bool", "scaffold into a non-empty foreign dir"),
        ],
        exits: &[Ok, Usage, Conflict, NeedsHuman, Internal],
    },
    super::cmds::PLUGIN_NEW,
    crate::register::spec::RAVENS,
    crate::register::spec::REGISTER,
    crate::relink::CMD,
    crate::addrm::REMOVE,
    crate::spend::spec::CI,
    crate::spend::spec::RELEASE,
    crate::spend::spec::RESERVE,
    crate::spend::spec::SETTLE,
    crate::spend::spec::STATUS,
    super::cmds::VERSION,
];

/// `data` of `lilith help --json`. No version string, so the golden stays stable.
pub fn tree() -> Value {
    let cmds: Vec<Value> = COMMANDS
        .iter()
        .map(|c| {
            json!({
                "name": c.path.join(" "),
                "schema": super::schema(c.id),
                "summary": c.summary,
                "args": c.args.iter().map(|(n, t, r)| json!({"name": n, "type": t, "required": r})).collect::<Vec<_>>(),
                "flags": c.flags.iter().map(|(n, t, h)| json!({"name": n, "type": t, "help": h})).collect::<Vec<_>>(),
                "exit_codes": c.exits.iter().map(|e| e.code()).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "cli": "lilith",
        "contract_version": CONTRACT_VERSION,
        "envelope": {
            "fields": ["schema", "ok", "data", "error"],
            "error": ["code", "message", "needs_human", "instruction"],
        },
        "exit_codes": EXITS.iter().map(|e| json!({"code": e.code(), "name": e.name(), "meaning": e.meaning()})).collect::<Vec<_>>(),
        "commands": cmds,
    })
}

/// One sorted line per contract fact. `contract version` scopes the `exit` lines, `cmd <n>
/// version` that command's lines: a scope may lose lines only when its version went up.
pub fn lines() -> Vec<String> {
    let mut out: Vec<String> = EXITS
        .iter()
        .map(|e| format!("exit {} {}", e.code(), e.name()))
        .collect();
    out.push(format!("contract version {CONTRACT_VERSION}"));
    for c in COMMANDS {
        let n = c.path.join("_");
        out.push(format!("cmd {n} schema lilith.cli/{}", c.id));
        out.push(format!("cmd {n} version {}", c.version));
        for (a, t, r) in c.args {
            let req = if *r { "required" } else { "optional" };
            out.push(format!("cmd {n} arg {a} {t} {req}"));
        }
        for (f, t, _) in c.flags {
            out.push(format!("cmd {n} flag {f} {t}"));
        }
        out.extend(c.exits.iter().map(|e| format!("cmd {n} exit {}", e.code())));
    }
    out.sort();
    out
}
