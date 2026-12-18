//! Contract rows for `lilith add` / `lilith remove` (listed in contract::spec).

use crate::contract::spec::{Cmd, Flag, JSON};
use crate::contract::Exit;

const FLAGS: &[Flag] = &[
    (
        "--dir",
        "path",
        "product root holding lilith.toml (default: .)",
    ),
    JSON,
];
const EXITS: &[Exit] = &[Exit::Ok, Exit::Usage, Exit::Guard, Exit::Internal];
/// add also takes an organ (W1-40): a differing organ file is a conflict, never overwritten.
const ADD_EXITS: &[Exit] = &[
    Exit::Ok,
    Exit::Usage,
    Exit::Guard,
    Exit::Conflict,
    Exit::Internal,
];

pub const ADD: Cmd = Cmd {
    id: "add",
    path: &["add"],
    version: 1,
    summary: "enable a plugin: lilith.toml + server cargo feature",
    args: &[("plugin", "string", true)],
    flags: FLAGS,
    exits: ADD_EXITS,
};

pub const REMOVE: Cmd = Cmd {
    id: "remove",
    path: &["remove"],
    version: 1,
    summary: "disable a plugin; its data, tables and migrations stay on disk",
    args: &[("plugin", "string", true)],
    flags: FLAGS,
    exits: EXITS,
};
