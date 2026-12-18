//! diff(current, desired) as a human-readable plan. Rules match by id.

use std::collections::BTreeMap;
use std::fmt;

use super::{Lifecycle, Rule};

/// One line of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Add(Rule),
    Remove(Rule),
    Update { from: Rule, to: Rule },
    Keep(Rule),
}

/// What apply would do, plus retention only a keeper can decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    desired: Lifecycle,
    changes: Vec<Change>,
    needs_human: Vec<&'static str>,
}

/// Compare the bucket's `current` rules (from the provider or the last apply; empty when
/// unknown) with `desired`.
pub fn diff(current: &[Rule], desired: &Lifecycle) -> Plan {
    let mut by_id: BTreeMap<&str, (Option<&Rule>, Option<&Rule>)> = BTreeMap::new();
    for r in current {
        by_id.entry(r.id()).or_default().0 = Some(r);
    }
    for r in desired.rules() {
        by_id.entry(r.id()).or_default().1 = Some(r);
    }
    let changes = by_id
        .into_values()
        .filter_map(|pair| match pair {
            (None, Some(d)) => Some(Change::Add(d.clone())),
            (Some(c), None) => Some(Change::Remove(c.clone())),
            (Some(c), Some(d)) if c == d => Some(Change::Keep(d.clone())),
            (Some(c), Some(d)) => Some(Change::Update {
                from: c.clone(),
                to: d.clone(),
            }),
            (None, None) => None,
        })
        .collect();
    Plan {
        needs_human: desired.needs_human(),
        desired: desired.clone(),
        changes,
    }
}

impl Plan {
    /// The rule set apply would write.
    pub fn desired(&self) -> &Lifecycle {
        &self.desired
    }
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
    pub fn needs_human(&self) -> &[&'static str] {
        &self.needs_human
    }
    /// True when the provider config would not change (needs_human lines do not count).
    pub fn is_noop(&self) -> bool {
        self.changes.iter().all(|c| matches!(c, Change::Keep(_)))
    }
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let d = &self.desired;
        writeln!(f, "lifecycle plan: {} ({})", d.bucket(), d.kind().suffix())?;
        let mut n = [0usize; 4];
        for c in &self.changes {
            match c {
                Change::Add(r) => {
                    n[0] += 1;
                    writeln!(f, "+ add     {}: {}", r.id(), r.describe())?;
                }
                Change::Update { from, to } => {
                    n[1] += 1;
                    let (a, b) = (from.describe(), to.describe());
                    writeln!(f, "~ change  {}: {a} -> {b}", to.id())?;
                }
                Change::Remove(r) => {
                    n[2] += 1;
                    writeln!(f, "- remove  {}: {}", r.id(), r.describe())?;
                }
                Change::Keep(r) => {
                    n[3] += 1;
                    writeln!(f, "= keep    {}: {}", r.id(), r.describe())?;
                }
            }
        }
        for h in &self.needs_human {
            writeln!(f, "! needs_human  {h}")?;
        }
        writeln!(
            f,
            "summary: {} add, {} change, {} remove, {} keep, {} needs_human",
            n[0],
            n[1],
            n[2],
            n[3],
            self.needs_human.len()
        )
    }
}
