//! Contract rows for `lilith register` and `lilith ravens probe` (card W8-03).

use crate::contract::spec::{Cmd, JSON};
use crate::contract::Exit::{Conflict, Guard, Internal, Ok, Usage};

pub const REGISTER: Cmd = Cmd {
    id: "register",
    path: &["register"],
    version: 1,
    summary: "DNS rows, mail plan, name warnings and the owner box for a new name; --write keeps a record in the repo",
    args: &[("domain", "string", true)],
    flags: &[
        ("--dir", "path", "product repo for --write (default .)"),
        ("--host", "string", "deploy host for the deploy step (default <host>)"),
        ("--ip", "string", "box IPv4 for the A row (default <box-ip>)"),
        JSON,
        ("--mail", "string", "none|send|receive (default send)"),
        ("--parent", "string", "parent zone when the name is a subdomain"),
        ("--port", "int", "service port behind the vhost (default 8787)"),
        ("--write", "bool", "write ops/register/<domain>.toml inside the repo"),
    ],
    exits: &[Ok, Usage, Guard, Conflict, Internal],
};

pub const RAVENS: Cmd = Cmd {
    id: "ravens-probe",
    path: &["ravens", "probe"],
    version: 1,
    summary: "is the name up and safe: DNS, https, no .env/.git served",
    args: &[("host", "string", true)],
    flags: &[("--ip", "string", "expected A answer"), JSON],
    exits: &[Ok, Usage, Guard],
};
