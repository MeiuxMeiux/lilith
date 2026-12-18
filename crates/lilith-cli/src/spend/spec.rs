//! Contract entries for `lilith spend *` and `lilith art quote` (card W5-06).

use crate::contract::spec::{Cmd, Flag, JSON};
use crate::contract::Exit::{Budget, Conflict, Internal, Ok, Usage};

const CONFIG: Flag = (
    "--config",
    "path",
    "product lilith.toml (default lilith.toml)",
);
const PRICES: Flag = (
    "--prices",
    "path",
    "price table override (default: built in)",
);

pub const ART_QUOTE: Cmd = Cmd {
    id: "art-quote",
    path: &["art", "quote"],
    version: 1,
    summary: "price n images; never calls a provider, writes nothing",
    args: &[("n", "int", true)],
    flags: &[
        JSON,
        PRICES,
        ("--size", "int", "512|1024|2048 (default 1024)"),
    ],
    exits: &[Ok, Usage],
};

pub const CI: Cmd = Cmd {
    id: "spend-ci",
    path: &["spend", "ci"],
    version: 1,
    summary: "charge CI minutes to scope ci; one charge per run id",
    args: &[("minutes", "int", true)],
    flags: &[
        CONFIG,
        JSON,
        PRICES,
        ("--run", "string", "CI run id (required)"),
    ],
    exits: &[Ok, Usage, Budget, Internal],
};

pub const RELEASE: Cmd = Cmd {
    id: "spend-release",
    path: &["spend", "release"],
    version: 1,
    summary: "give a hold back (the call never ran); the row stays",
    args: &[("hold", "string", true)],
    flags: &[CONFIG, JSON],
    exits: &[Ok, Usage, Conflict, Internal],
};

pub const RESERVE: Cmd = Cmd {
    id: "spend-reserve",
    path: &["spend", "reserve"],
    version: 1,
    summary: "price and hold source.item x qty against the scope caps",
    args: &[("item", "string", true), ("qty", "int", true)],
    flags: &[
        CONFIG,
        JSON,
        PRICES,
        ("--scope", "string", "budget scope (required)"),
        ("--ttl", "int", "hold lifetime in seconds (default 900)"),
    ],
    exits: &[Ok, Usage, Budget, Internal],
};

pub const SETTLE: Cmd = Cmd {
    id: "spend-settle",
    path: &["spend", "settle"],
    version: 1,
    summary: "commit a hold as spent, at most the reserved qty",
    args: &[("hold", "string", true)],
    flags: &[
        ("--actual", "int", "units really used (default: reserved)"),
        CONFIG,
        JSON,
    ],
    exits: &[Ok, Usage, Conflict, Internal],
};

pub const STATUS: Cmd = Cmd {
    id: "spend-status",
    path: &["spend", "status"],
    version: 1,
    summary: "day and month held + committed vs caps, per scope",
    args: &[],
    flags: &[
        CONFIG,
        JSON,
        ("--scope", "string", "one scope (default: all)"),
    ],
    exits: &[Ok, Usage, Internal],
};
