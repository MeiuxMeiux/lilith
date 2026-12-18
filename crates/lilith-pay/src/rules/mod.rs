//! Purchase rules: pure functions over a cart. No I/O, no clock, no network.
//! Callers resolve the buyer's history and age proof; `check` only decides.
mod block;
mod cap;
mod restrict;

pub use block::Blocklist;
pub use cap::{CapLimit, CapTarget, CapWindow, PurchaseCap};
pub use restrict::Restriction;

/// Stable blocker codes. Add, never rename: UIs and plugins match on these.
pub mod codes {
    pub const BLOCKED: &str = "rules.blocked";
    pub const REGION: &str = "rules.region";
    pub const AGE: &str = "rules.age";
    pub const CAP: &str = "rules.cap";

    /// Every code, in the order blockers sort within one line.
    pub const ALL: &[&str] = &[BLOCKED, REGION, AGE, CAP];
}

/// One cart line. `cents` is the unit price; the line total is `qty * cents`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub sku: String,
    pub category: String,
    pub qty: u32,
    pub cents: i64,
}

impl Line {
    /// Line total in cents, widened so no cart can overflow it.
    pub fn total(&self) -> i128 {
        i128::from(self.qty) * i128::from(self.cents)
    }
}

/// Who is buying. `age_verified` is the min age the buyer proved (see `gate`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buyer {
    pub id: Option<String>,
    pub region: String,
    pub age_verified: Option<u8>,
    pub email_hash: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cart {
    pub lines: Vec<Line>,
    pub buyer: Buyer,
}

/// The rule set a shop configures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rules {
    pub restrictions: Vec<Restriction>,
    pub caps: Vec<PurchaseCap>,
    pub blocklist: Blocklist,
}

/// Lines this buyer already bought in the current day window, supplied by the caller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub lines: Vec<Line>,
}

/// Why a cart cannot be bought. `line` indexes `Cart::lines`; None = whole order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blocker {
    pub code: &'static str,
    pub line: Option<usize>,
}

impl Blocker {
    /// Buyer-facing text. Neutral by design: never names a list, region rule or limit.
    pub fn message(&self) -> &'static str {
        match self.code {
            codes::REGION => "This item is not available in your region.",
            codes::AGE => "This item requires age verification.",
            codes::CAP => "This order is over the purchase limit for an item.",
            _ => "This order cannot be completed.",
        }
    }

    fn rank(&self) -> (Option<usize>, usize) {
        let code = codes::ALL.iter().position(|c| *c == self.code);
        (self.line, code.unwrap_or(usize::MAX))
    }
}

/// Every blocker for `cart`, sorted: whole-order first, then by line, then by code
/// order in `codes::ALL`. Duplicates (same code, same line) collapse to one.
pub fn check(cart: &Cart, rules: &Rules, history: &History) -> Vec<Blocker> {
    let mut out = Vec::new();
    if rules.blocklist.matches(&cart.buyer) {
        out.push(Blocker {
            code: codes::BLOCKED,
            line: None,
        });
    }
    for r in &rules.restrictions {
        r.check(cart, &mut out);
    }
    for c in &rules.caps {
        c.check(cart, history, &mut out);
    }
    out.sort_by_key(Blocker::rank);
    out.dedup();
    out
}
