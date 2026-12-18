//! A test spend ledger with the host's K1-08 semantics: caps per (scope, period), a
//! missing month cap is $0, a missing day cap is no extra limit; held + committed
//! count against a cap; released holds count nothing.

use std::collections::HashMap;
use std::sync::Mutex;

use genart::budget::{CapHit, Spend, SpendError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum St {
    Held(u64),
    Committed(u64),
    Released,
}

#[derive(Debug, Default)]
pub struct Book {
    pub caps: HashMap<(String, &'static str), u64>,
    pub holds: Mutex<Vec<(String, St)>>,
}

impl Book {
    /// The shipped default: no cap rows, so the month cap is $0.
    pub fn zero() -> Self {
        Self::default()
    }

    /// A month cap set by an owner (test setup only).
    pub fn month(scope: &str, micros: u64) -> Self {
        let mut b = Self::default();
        b.caps.insert((scope.into(), "month"), micros);
        b
    }

    pub fn states(&self) -> Vec<St> {
        self.holds.lock().unwrap().iter().map(|h| h.1).collect()
    }

    fn spent(&self, scope: &str) -> u64 {
        let h = self.holds.lock().unwrap();
        h.iter()
            .filter(|(s, _)| s == scope)
            .map(|(_, st)| match st {
                St::Held(m) | St::Committed(m) => *m,
                St::Released => 0,
            })
            .sum()
    }

    fn set(&self, id: &str, st: St) -> Result<(), SpendError> {
        let i: usize = id
            .parse()
            .map_err(|_| SpendError::Ledger("bad id".into()))?;
        let mut h = self.holds.lock().unwrap();
        match h.get_mut(i) {
            Some((_, cur @ St::Held(_))) => {
                *cur = st;
                Ok(())
            }
            _ => Err(SpendError::Ledger(format!("{id} not held"))),
        }
    }
}

impl Spend for Book {
    fn check(&self, scope: &str, micros: u64) -> Result<(), SpendError> {
        for period in ["day", "month"] {
            let cap = match (self.caps.get(&(scope.to_string(), period)), period) {
                (Some(c), _) => *c,
                (None, "month") => 0,
                (None, _) => continue,
            };
            let spent = self.spent(scope);
            if cap == 0 || spent.saturating_add(micros) > cap {
                return Err(SpendError::Cap(CapHit {
                    scope: scope.into(),
                    period,
                    cap_micros: cap,
                    spent_micros: spent,
                    asked_micros: micros,
                }));
            }
        }
        Ok(())
    }
    fn reserve(&self, scope: &str, _provider: &str, micros: u64) -> Result<String, SpendError> {
        self.check(scope, micros)?;
        let mut h = self.holds.lock().unwrap();
        h.push((scope.into(), St::Held(micros)));
        Ok((h.len() - 1).to_string())
    }
    fn commit(&self, id: &str, actual: u64) -> Result<(), SpendError> {
        self.set(id, St::Committed(actual))
    }
    fn release(&self, id: &str) -> Result<(), SpendError> {
        self.set(id, St::Released)
    }
}
