//! Dantalion items as one lilith-search kind (`dantalion`). The FTS5 table follows
//! `dantalion_items` through triggers, so [`Searchable::index`] has nothing to add;
//! `remove` drops one derived row (the item stays); `rebuild` regenerates the index
//! from the items table in one statement (FTS5 `rebuild`, external content).

use lilith_search::{score, Expr, Hit, Rebuilt, Searchable, Sink};
use lilith_store::params;

use crate::Archive;

/// The search source over the archive.
#[derive(Debug, Clone)]
pub struct ItemSearch(pub Archive);

fn err(e: impl std::fmt::Display) -> lilith_search::Error {
    lilith_search::Error(e.to_string())
}

/// Plain-text snippet: the first `n` characters, whitespace folded.
fn snip(s: &str, n: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(n) {
        Some((at, _)) => format!("{}…", &flat[..at]),
        None => flat,
    }
}

const DROP_ROW: &str = "INSERT INTO dantalion_fts (dantalion_fts, rowid, title, body)
    SELECT 'delete', seq, title, body FROM dantalion_items WHERE id = ?1";

const HITS: &str = "SELECT json_array(json_array(i.id, i.community, i.title, i.body), f.rank)
    FROM dantalion_fts f
    JOIN dantalion_items i ON i.seq = f.rowid
    WHERE f.dantalion_fts = ?1 ORDER BY f.rank, i.seq LIMIT ?2";

impl Searchable for ItemSearch {
    fn kind(&self) -> &'static str {
        "dantalion"
    }

    fn index(&self, id: &str) -> lilith_search::Result<()> {
        // Triggers already indexed it; check it exists so a bad id is visible.
        self.0.item(id).map_err(err)?;
        Ok(())
    }

    fn remove(&self, id: &str) -> lilith_search::Result<()> {
        self.0
            .store
            .write(|c| c.execute(DROP_ROW, [id]))
            .map_err(err)?;
        Ok(())
    }

    fn rebuild(&self, sink: &mut dyn Sink) -> lilith_search::Result<()> {
        let q = "INSERT INTO dantalion_fts (dantalion_fts) VALUES ('rebuild')";
        self.0.store.write(|c| c.execute(q, [])).map_err(err)?;
        let rows = self.0.count(None).map_err(err)?;
        sink.rebuilt(Rebuilt::new(
            self.kind(),
            1,
            usize::try_from(rows).unwrap_or(0),
        ));
        Ok(())
    }

    fn query(&self, expr: &Expr, limit: usize) -> lilith_search::Result<Vec<Hit>> {
        let n = i64::try_from(limit).unwrap_or(i64::MAX);
        type Row = (String, String, String, String);
        let rows: Vec<(String,)> = self
            .0
            .store
            .read(|c| c.all(HITS, params![expr.as_str(), n]))
            .map_err(err)?;
        let parse = |(j,): &(String,)| serde_json::from_str::<(Row, f64)>(j).ok();
        Ok(rows
            .iter()
            .filter_map(parse)
            .map(|((id, community, title, body), rank)| Hit {
                kind: self.kind().into(),
                title: if title.is_empty() {
                    snip(&body, 80)
                } else {
                    title
                },
                snippet: snip(&body, 160),
                url: format!("/p/dantalion/c/{community}/{id}"),
                id,
                score: score(rank),
            })
            .collect())
    }
}
