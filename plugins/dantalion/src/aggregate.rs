//! Aggregation (W7-02): an entity's effective labels counted by community and period.
//! Every bucket carries its sample size, a raw score `(pos - neg) / n`, a score shrunk
//! toward 0 by `prior_k` pseudo-samples, a `small` flag under `min_n`, and the item
//! query (`rows`) that lists exactly the items behind its numbers.

use std::collections::BTreeMap;

use serde::Serialize;

pub use crate::period::Period;

use crate::entity::{Entities, Entity};
use crate::label::{effective, Label};
use crate::{ItemRow, Result};

/// Shrinkage and the small-sample line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shrink {
    pub prior_k: f64,
    pub min_n: i64,
}

impl Default for Shrink {
    fn default() -> Self {
        Self {
            prior_k: 10.0,
            min_n: 20,
        }
    }
}

/// One community x period cell.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bucket {
    pub community: String,
    pub from: i64,
    pub to: i64,
    pub n: i64,
    pub pos: i64,
    pub neg: i64,
    pub neu: i64,
    pub human: i64,
    pub raw: f64,
    pub shrunk: f64,
    pub small: bool,
    /// Path (under the plugin mount) listing the items behind this bucket.
    pub rows: String,
}

/// An entity's labelled items with their effective label, newest first.
pub fn labelled(
    es: &Entities,
    e: &Entity,
    community: Option<&str>,
) -> Result<Vec<(ItemRow, Label, bool)>> {
    let eff = effective(&es.0, &e.name)?;
    let mut v: Vec<_> = es
        .items(e, community)?
        .into_iter()
        .filter_map(|i| eff.get(&i.id).map(|(l, h)| (i, *l, *h)))
        .collect();
    v.sort_by(|a, b| {
        b.0.created_at
            .cmp(&a.0.created_at)
            .then(a.0.id.cmp(&b.0.id))
    });
    Ok(v)
}

/// Buckets by community and `period`, oldest first within a community.
pub fn aggregate(
    es: &Entities,
    e: &Entity,
    community: Option<&str>,
    period: Period,
    s: Shrink,
) -> Result<Vec<Bucket>> {
    let mut cells: BTreeMap<(String, i64, i64), [i64; 4]> = BTreeMap::new();
    for (i, l, h) in labelled(es, e, community)? {
        let (from, to) = period.span(i.created_at);
        let c = cells.entry((i.community.clone(), from, to)).or_default();
        let k = match l {
            Label::Pos => 0,
            Label::Neg => 1,
            Label::Neu => 2,
        };
        c[k] += 1;
        c[3] += i64::from(h);
    }
    let out = cells
        .into_iter()
        .map(|((community, from, to), [pos, neg, neu, human])| {
            let n = pos + neg + neu;
            let diff = (pos - neg) as f64;
            let rows = format!(
                "/e/{}/items?community={community}&from={from}&to={}",
                e.name,
                if to == i64::MAX { 0 } else { to }
            );
            Bucket {
                raw: round(diff / n.max(1) as f64),
                shrunk: round(diff / (n as f64 + s.prior_k.max(0.0)).max(1.0)),
                small: n < s.min_n,
                community,
                from,
                to,
                n,
                pos,
                neg,
                neu,
                human,
                rows,
            }
        });
    Ok(out.collect())
}

fn round(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}
