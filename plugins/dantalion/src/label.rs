//! Labels (W7-02): one row per (item, entity, labeller, model). A labelling pass asks a
//! [`Labeller`] only about items that have no row from that labeller and model yet, so
//! a rerun costs $0; paid labellers stop at the budget (default $0). A person's label
//! (`human`) outranks every model label in [`effective`].

use std::collections::BTreeMap;

use lilith_store::params;
use serde::Serialize;

pub use crate::lexicon::Lexicon;
use crate::{Archive, Error, ItemRow, Result};

/// Positive, negative or neutral toward the entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    Pos,
    Neg,
    Neu,
}

impl Label {
    pub const ALL: [Label; 3] = [Label::Pos, Label::Neg, Label::Neu];
    pub fn as_str(self) -> &'static str {
        match self {
            Label::Pos => "pos",
            Label::Neg => "neg",
            Label::Neu => "neu",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.as_str() == s)
    }
}

/// A model or rule that labels one item for one entity; `Ok((label, cost in micro-dollars))`.
pub trait Labeller: Send + Sync {
    fn id(&self) -> &str;
    fn model(&self) -> &str;
    fn label(&self, item: &ItemRow, entity: &str) -> std::result::Result<(Label, i64), String>;
}

/// What one pass did: items newly labelled, items already cached, micro-dollars spent,
/// and whether the budget stopped it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Pass {
    pub labelled: usize,
    pub cached: usize,
    pub spent_micros: i64,
    pub stopped_at_budget: bool,
}

const PUT: &str = "INSERT INTO dantalion_labels (item_id, entity, labeller, model, label, human,
    cost_micros, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
    ON CONFLICT (item_id, entity, labeller, model) DO UPDATE SET label = excluded.label,
    at = excluded.at WHERE excluded.human = 1";
const HAS: &str = "SELECT count(*) FROM dantalion_labels
    WHERE item_id = ?1 AND entity = ?2 AND labeller = ?3 AND model = ?4";

/// Label every item in `items` for `entity` that `l` has not labelled yet. A labeller
/// error stops the pass (the rows already written stay).
pub fn pass(
    a: &Archive,
    entity: &str,
    items: &[ItemRow],
    l: &dyn Labeller,
    budget: i64,
) -> Result<Pass> {
    let mut out = Pass::default();
    for it in items {
        let k = params![it.id, entity, l.id(), l.model()];
        if a.store.read(|c| c.one::<(i64,)>(HAS, k))?.0 > 0 {
            out.cached += 1;
            continue;
        }
        let (label, cost) = l.label(it, entity).map_err(Error::Invalid)?;
        if out.spent_micros + cost > budget {
            out.stopped_at_budget = true;
            break;
        }
        let p = params![
            it.id,
            entity,
            l.id(),
            l.model(),
            label.as_str(),
            0,
            cost,
            a.now()
        ];
        a.store.write(|c| c.execute(PUT, p).map(|_| ()))?;
        out.spent_micros += cost;
        out.labelled += 1;
    }
    Ok(out)
}

/// A person's label for `item` (labeller `human:<member>`); a second call replaces it.
pub fn human(a: &Archive, item: &str, entity: &str, by: &str, label: Label) -> Result<()> {
    if a.item(item)?.is_none() {
        return Err(Error::Invalid("no such item".into()));
    }
    let who = format!("human:{by}");
    let p = params![item, entity, who, "", label.as_str(), 1, 0, a.now()];
    Ok(a.store.write(|c| c.execute(PUT, p).map(|_| ()))?)
}

/// The label that counts per item for `entity`: the newest human label, else the newest
/// model label (ties: labeller id). `(label, human)` by item id.
pub fn effective(a: &Archive, entity: &str) -> Result<BTreeMap<String, (Label, bool)>> {
    let q = "SELECT item_id, label, human FROM dantalion_labels WHERE entity = ?1
             ORDER BY item_id, human, at, labeller";
    let rows: Vec<(String, String, i64)> = a.store.read(|c| c.all(q, [entity]))?;
    let mut out = BTreeMap::new();
    for (id, l, h) in rows {
        if let Some(l) = Label::parse(&l) {
            out.insert(id, (l, h == 1)); // later rows (human, newer) win
        }
    }
    Ok(out)
}
