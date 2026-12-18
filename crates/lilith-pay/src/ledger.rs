//! Where payment records live. In memory here; the commerce plugin persists later by
//! implementing `Ledger` over its own tables.
use crate::driver::PaymentId;
use crate::error::{codes, PayError};
use crate::status::Payment;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Record store for payments. `next_id` mints, `insert` adds (never overwrites),
/// `update` replaces an existing record with its new state.
pub trait Ledger: Send + Sync + std::fmt::Debug {
    fn next_id(&self, prefix: &str) -> Result<PaymentId, PayError>;
    fn insert(&self, p: Payment) -> Result<(), PayError>;
    fn get(&self, id: &PaymentId) -> Result<Payment, PayError>;
    fn update(&self, p: Payment) -> Result<(), PayError>;
}

/// (last minted sequence number, records by id)
type Book = (u64, BTreeMap<PaymentId, Payment>);

#[derive(Debug, Default)]
pub struct MemLedger {
    inner: Mutex<Book>,
}

impl MemLedger {
    pub fn new() -> Self {
        Self::default()
    }
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Book>, PayError> {
        self.inner
            .lock()
            .map_err(|_| PayError::new(codes::LEDGER, "ledger lock poisoned"))
    }
}

fn missing(id: &PaymentId) -> PayError {
    PayError::new(codes::NOT_FOUND, format!("no payment {}", id.0))
}

impl Ledger for MemLedger {
    fn next_id(&self, prefix: &str) -> Result<PaymentId, PayError> {
        let mut g = self.lock()?;
        g.0 += 1;
        Ok(PaymentId(format!("{prefix}_{}", g.0)))
    }
    fn insert(&self, p: Payment) -> Result<(), PayError> {
        let mut g = self.lock()?;
        if g.1.contains_key(p.id()) {
            return Err(PayError::new(codes::LEDGER, "duplicate payment id"));
        }
        g.1.insert(p.id().clone(), p);
        Ok(())
    }
    fn get(&self, id: &PaymentId) -> Result<Payment, PayError> {
        self.lock()?.1.get(id).cloned().ok_or_else(|| missing(id))
    }
    fn update(&self, p: Payment) -> Result<(), PayError> {
        let mut g = self.lock()?;
        match g.1.get_mut(p.id()) {
            Some(slot) => {
                *slot = p;
                Ok(())
            }
            None => Err(missing(p.id())),
        }
    }
}
