//! Contract rows for `lilith cards` (help --json, --contract goldens).

use crate::contract::spec::{Cmd, Flag, JSON};
use crate::contract::Exit;

const DIR: Flag = (
    "--dir",
    "path",
    "repo root holding docs/CARDS.md (default .)",
);
pub const USAGE: &str = "lilith cards check|status [--dir D] [--json]\n  \
lilith cards new <ID> <title> [--depends L] [--paths L] [--dir D] [--json]";

pub const CHECK: Cmd = Cmd {
    id: "cards-check",
    path: &["cards", "check"],
    version: 1,
    summary: "card graph check: no dependency cycle, no owned-path overlap within a wave",
    args: &[],
    flags: &[DIR, JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::Guard],
};

pub const NEW: Cmd = Cmd {
    id: "cards-new",
    path: &["cards", "new"],
    version: 1,
    summary: "append a card skeleton to its wave in docs/CARDS.md",
    args: &[("id", "string", true), ("title", "string", true)],
    flags: &[
        ("--depends", "list", "comma list of card ids (default none)"),
        DIR,
        JSON,
        (
            "--paths",
            "list",
            "comma list of owned paths (default TODO/)",
        ),
    ],
    exits: &[
        Exit::Ok,
        Exit::Usage,
        Exit::Guard,
        Exit::Conflict,
        Exit::Internal,
    ],
};

pub const STATUS: Cmd = Cmd {
    id: "cards-status",
    path: &["cards", "status"],
    version: 1,
    summary: "done/open per card and per wave, the scripts/status.sh rule",
    args: &[],
    flags: &[DIR, JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::Internal],
};
