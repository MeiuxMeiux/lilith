//! Best combo set: each line joins at most one combo instance; a combo applies
//! only when every one of its skus is matched to a distinct unused line.
//!
//! Exhaustive branch-and-bound. Canonical order: lines by index, "leave the line
//! out" before "use it", combos by id, partner lines by index. A candidate replaces
//! the best only when strictly better, so ties keep the first found (fewest combos).
use crate::book::Combo;
use crate::error::{codes, PricingError, Result};
use crate::round::bps_of;

/// Hard ceiling on search nodes, so a hostile cart cannot stall the caller.
const NODE_BUDGET: u64 = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ComboUse {
    pub combo: usize,
    /// (line index, cents off that line), ascending by line index.
    pub lines: Vec<(usize, i64)>,
}

struct Search<'a> {
    skus: &'a [&'a str],
    list: &'a [i64],
    combos: &'a [Combo],
    order: Vec<usize>,
    /// Per-line best possible off, for the upper bound.
    ub: Vec<i64>,
    used: Vec<bool>,
    cur: Vec<ComboUse>,
    cur_off: i64,
    best: Vec<ComboUse>,
    best_off: i64,
    nodes: u64,
}

pub(crate) fn best(skus: &[&str], list: &[i64], combos: &[Combo]) -> Result<Vec<ComboUse>> {
    let mut order: Vec<usize> = (0..combos.len()).collect();
    order.sort_by(|a, b| combos[*a].id.cmp(&combos[*b].id));
    let ub = skus
        .iter()
        .zip(list)
        .map(|(s, l)| {
            let bps = combos
                .iter()
                .filter(|c| c.skus.iter().any(|k| k == s))
                .map(|c| c.off_bps)
                .max()
                .unwrap_or(0);
            bps_of(*l, bps)
        })
        .collect();
    let mut s = Search {
        skus,
        list,
        combos,
        order,
        ub,
        used: vec![false; skus.len()],
        cur: Vec::new(),
        cur_off: 0,
        best: Vec::new(),
        best_off: 0,
        nodes: 0,
    };
    s.go(0)?;
    Ok(s.best)
}

impl Search<'_> {
    fn go(&mut self, i: usize) -> Result<()> {
        self.nodes += 1;
        if self.nodes > NODE_BUDGET {
            return Err(PricingError::new(
                codes::TOO_MANY_LINES,
                "combo search budget exceeded; merge duplicate lines",
            ));
        }
        let rest: i64 = (i..self.skus.len())
            .filter(|j| !self.used[*j])
            .map(|j| self.ub[j])
            .sum();
        if self.cur_off + rest <= self.best_off {
            return Ok(()); // cannot strictly beat the best
        }
        if i == self.skus.len() {
            self.best = self.cur.clone();
            self.best_off = self.cur_off;
            return Ok(());
        }
        if self.used[i] {
            return self.go(i + 1);
        }
        self.go(i + 1)?;
        for c in self.order.clone() {
            let combo = &self.combos[c];
            if !combo.skus.iter().any(|k| k == self.skus[i]) {
                continue;
            }
            let others: Vec<&str> = combo
                .skus
                .iter()
                .map(String::as_str)
                .filter(|k| *k != self.skus[i])
                .collect();
            self.used[i] = true;
            self.fill(c, i, &others, &mut vec![i])?;
            self.used[i] = false;
        }
        Ok(())
    }

    fn fill(
        &mut self,
        c: usize,
        anchor: usize,
        others: &[&str],
        picked: &mut Vec<usize>,
    ) -> Result<()> {
        let Some((want, more)) = others.split_first() else {
            let bps = self.combos[c].off_bps;
            let mut lines: Vec<(usize, i64)> = picked
                .iter()
                .map(|j| (*j, bps_of(self.list[*j], bps)))
                .collect();
            lines.sort_unstable();
            let off: i64 = lines.iter().map(|l| l.1).sum();
            self.cur.push(ComboUse { combo: c, lines });
            self.cur_off += off;
            self.go(anchor + 1)?;
            self.cur_off -= off;
            self.cur.pop();
            return Ok(());
        };
        for j in anchor + 1..self.skus.len() {
            if !self.used[j] && self.skus[j] == *want {
                self.used[j] = true;
                picked.push(j);
                self.fill(c, anchor, more, picked)?;
                picked.pop();
                self.used[j] = false;
            }
        }
        Ok(())
    }
}
