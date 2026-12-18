//! Contract rows for `lilith deploy *` (card W8-01, Janus).

use crate::contract::spec::{Cmd, Flag, JSON};
use crate::contract::Exit::{Conflict, Guard, Internal, Ok, Usage};

const ROOT: Flag = (
    "--root",
    "path",
    "deploy root on the box (holds releases/, current)",
);
const BIN: Flag = (
    "--bin",
    "path",
    "the new binary to ship (local path on the box)",
);
const UID: Flag = (
    "--uid",
    "int",
    "expected owner uid (default: the running user)",
);
const HEALTH: Flag = ("--health", "string", "shell command; non-zero = unhealthy");
const RESTART: Flag = ("--restart", "string", "shell command run after each switch");

pub const PLAN: Cmd = Cmd {
    id: "deploy-plan",
    path: &["deploy", "plan"],
    version: 1,
    summary: "print the exact deploy steps and a owner box; writes nothing",
    args: &[],
    flags: &[
        ("--bin", "string", "binary name (default: <product>)"),
        (
            "--health",
            "string",
            "health URL on the box (default: loopback /healthz)",
        ),
        ("--host", "string", "target host (required)"),
        JSON,
        (
            "--product",
            "string",
            "product name (default: lilith.toml or `product`)",
        ),
        ("--root", "path", "deploy root (default: /srv/<product>)"),
        (
            "--unit",
            "string",
            "systemd unit (default: <product>.service)",
        ),
    ],
    exits: &[Ok, Usage],
};

pub const PREFLIGHT: Cmd = Cmd {
    id: "deploy-preflight",
    path: &["deploy", "preflight"],
    version: 1,
    summary: "ownership, fetch access, leftovers and live-binary drift; writes nothing",
    args: &[],
    flags: &[BIN, JSON, ROOT, UID],
    exits: &[Ok, Usage, Guard],
};

pub const SHIP: Cmd = Cmd {
    id: "deploy-ship",
    path: &["deploy", "ship"],
    version: 1,
    summary: "preflight, new release dir, atomic switch, health; unhealthy goes back by itself",
    args: &[],
    flags: &[BIN, HEALTH, JSON, RESTART, ROOT, UID],
    exits: &[Ok, Usage, Guard, Conflict, Internal],
};

pub const BACK: Cmd = Cmd {
    id: "deploy-back",
    path: &["deploy", "back"],
    version: 1,
    summary: "switch current to the release live before it; deletes nothing",
    args: &[],
    flags: &[JSON, RESTART, ROOT],
    exits: &[Ok, Usage, Guard, Internal],
};

pub const PROVE: Cmd = Cmd {
    id: "deploy-prove",
    path: &["deploy", "prove"],
    version: 1,
    summary: "the running binary's hash equals the live release; optional health",
    args: &[],
    flags: &[
        HEALTH,
        JSON,
        ("--pid", "int", "pid of the running service"),
        ("--pidfile", "path", "file holding that pid"),
        ROOT,
    ],
    exits: &[Ok, Usage, Guard],
};
