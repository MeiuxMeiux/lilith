//! Purchase caps per order or per buyer per day, by category or sku, on qty or cents.
//! Reaching the limit passes; one unit (or cent) over fails.
use super::{codes, Blocker, Cart, History, Line};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapWindow {
    PerOrder,
    /// Counts the caller-supplied `History` plus this cart.
    PerBuyerDay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapTarget {
    Category(String),
    Sku(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapLimit {
    MaxQty(u64),
    MaxCents(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseCap {
    pub window: CapWindow,
    pub target: CapTarget,
    pub limit: CapLimit,
}

impl PurchaseCap {
    fn hits(&self, line: &Line) -> bool {
        match &self.target {
            CapTarget::Category(c) => &line.category == c,
            CapTarget::Sku(s) => &line.sku == s,
        }
    }

    fn amount(&self, line: &Line) -> i128 {
        match self.limit {
            CapLimit::MaxQty(_) => i128::from(line.qty),
            CapLimit::MaxCents(_) => line.total(),
        }
    }

    fn max(&self) -> i128 {
        match self.limit {
            CapLimit::MaxQty(q) => i128::from(q),
            CapLimit::MaxCents(c) => i128::from(c),
        }
    }

    /// Flags the first cart line at which the running total goes over the limit.
    pub(super) fn check(&self, cart: &Cart, history: &History, out: &mut Vec<Blocker>) {
        let mut sum: i128 = match self.window {
            CapWindow::PerOrder => 0,
            CapWindow::PerBuyerDay => history
                .lines
                .iter()
                .filter(|l| self.hits(l))
                .map(|l| self.amount(l))
                .sum(),
        };
        for (i, line) in cart.lines.iter().enumerate() {
            if !self.hits(line) {
                continue;
            }
            sum += self.amount(line);
            if sum > self.max() {
                out.push(Blocker {
                    code: codes::CAP,
                    line: Some(i),
                });
                return;
            }
        }
    }
}
