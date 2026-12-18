//! The stable exit code table, defined once. PLAN §10 owns 0/2/3/4/5; 6 and 10 are
//! additions (card X12-02b), 1 (`heavy`, W4-04) too. `CONTRACT_VERSION` 2 is the one
//! sanctioned renumbering; adding a code is not a break.

/// Version of the exit table + envelope shape. Bump on any break (see spec::lines).
pub const CONTRACT_VERSION: u32 = 2;

/// Stable exit codes. Never renumber or remove one without bumping `CONTRACT_VERSION`;
/// `scripts/clicontract.sh` guards it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Ok,
    Heavy,
    Usage,
    NeedsHuman,
    Budget,
    Guard,
    Conflict,
    Internal,
}

/// Every exit code, in table order.
pub const EXITS: &[Exit] = &[
    Exit::Ok,
    Exit::Heavy,
    Exit::Usage,
    Exit::NeedsHuman,
    Exit::Budget,
    Exit::Guard,
    Exit::Conflict,
    Exit::Internal,
];

impl Exit {
    pub fn code(self) -> u8 {
        match self {
            Exit::Ok => 0,
            Exit::Heavy => 1,
            Exit::Usage => 2,
            Exit::NeedsHuman => 3,
            Exit::Budget => 4,
            Exit::Guard => 5,
            Exit::Conflict => 6,
            Exit::Internal => 10,
        }
    }

    /// The `error.code` string for this class.
    pub fn name(self) -> &'static str {
        match self {
            Exit::Ok => "ok",
            Exit::Heavy => "heavy",
            Exit::Usage => "usage",
            Exit::NeedsHuman => "needs_human",
            Exit::Budget => "budget",
            Exit::Guard => "guard",
            Exit::Conflict => "conflict",
            Exit::Internal => "internal",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            Exit::Ok => "success",
            Exit::Heavy => "lint: heavy verdict",
            Exit::Usage => "bad arguments or flags; fix the call",
            Exit::NeedsHuman => "a human must act; follow error.instruction",
            Exit::Budget => "refused by a ledger or spend cap; only the owner raises caps",
            Exit::Guard => "refused by policy or a security guard; an agent may not do this",
            Exit::Conflict => "existing state differs; nothing was overwritten",
            Exit::Internal => "unexpected failure (io or bug); safe to report",
        }
    }
}
