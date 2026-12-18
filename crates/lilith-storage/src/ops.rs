//! Operation counter by billing class, for the ledger.
//! Class A: put, delete, sign. Class B: get, head.

use std::sync::atomic::{AtomicU64, Ordering};

/// Billing class of a storage operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpClass {
    /// Mutating or signing operations: put, delete, sign-url.
    A,
    /// Reads: get, head.
    B,
}

/// A storage operation, mapped to its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Put,
    Get,
    Head,
    Delete,
    Sign,
}

impl Op {
    /// Billing class of this operation.
    pub fn class(self) -> OpClass {
        match self {
            Op::Put | Op::Delete | Op::Sign => OpClass::A,
            Op::Get | Op::Head => OpClass::B,
        }
    }
}

/// Point-in-time counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpCounts {
    pub class_a: u64,
    pub class_b: u64,
    pub puts: u64,
    pub gets: u64,
    pub heads: u64,
    pub deletes: u64,
    pub signs: u64,
}

/// Thread-safe counter; every adapter owns one and bumps it per call.
#[derive(Debug, Default)]
pub struct OpCounter {
    per_op: [AtomicU64; 5],
}

impl OpCounter {
    /// Record one operation.
    pub fn record(&self, op: Op) {
        self.per_op[op as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Read the current counts.
    pub fn snapshot(&self) -> OpCounts {
        let n = |op: Op| self.per_op[op as usize].load(Ordering::Relaxed);
        let (puts, gets, heads) = (n(Op::Put), n(Op::Get), n(Op::Head));
        let (deletes, signs) = (n(Op::Delete), n(Op::Sign));
        OpCounts {
            class_a: puts + deletes + signs,
            class_b: gets + heads,
            puts,
            gets,
            heads,
            deletes,
            signs,
        }
    }
}
