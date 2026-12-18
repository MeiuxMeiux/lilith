//! W4-10: published content as one [`Searchable`] kind over discover's own FTS5 index
//! (`content_fts_<n>` behind `content_fts_ptr`, see [`super::fts`]). `index`/`remove`
//! run the incremental [`Discover::sync`] (it re-reads visibility for every node);
//! `rebuild` is the additive [`Discover::rebuild`]. Hits are re-checked for visibility.

use std::collections::BTreeMap;

use lilith_search::{score, Expr, Hit, Rebuilt, Searchable, Sink};
use lilith_store::params;

use super::{fts, visible, Discover, DiscoverError};

/// The content search source.
#[derive(Debug, Clone)]
pub struct ContentSearch(pub Discover);

fn err(e: DiscoverError) -> lilith_search::Error {
    lilith_search::Error(e.to_string())
}

impl Searchable for ContentSearch {
    fn kind(&self) -> &'static str {
        "content"
    }

    fn index(&self, _id: &str) -> lilith_search::Result<()> {
        self.0.sync().map(drop).map_err(err)
    }

    fn remove(&self, _id: &str) -> lilith_search::Result<()> {
        self.0.sync().map(drop).map_err(err)
    }

    fn rebuild(&self, sink: &mut dyn Sink) -> lilith_search::Result<()> {
        let version = self.0.rebuild().map_err(err)?;
        let sql = format!("SELECT COUNT(*) FROM {}", fts::table(version));
        let (rows,): (i64,) = self.0.read(|c| Ok(c.one(&sql, [])?)).map_err(err)?;
        let rows = usize::try_from(rows).unwrap_or(0);
        sink.rebuilt(Rebuilt::new(self.kind(), version, rows));
        Ok(())
    }

    fn query(&self, expr: &Expr, limit: usize) -> lilith_search::Result<Vec<Hit>> {
        let base = &self.0.cfg().base;
        let fetch = i64::try_from(limit.saturating_mul(4)).unwrap_or(i64::MAX);
        let (rows, vis) = self
            .0
            .read(|c| {
                let Some(n) = fts::current(c)? else {
                    return Ok((Vec::new(), BTreeMap::new()));
                };
                let t = fts::table(n);
                let sql = format!(
                    "SELECT json_array(node_id, title, snippet({t}, -1, '', '', '…', 12),
                            bm25({t})) FROM {t} WHERE {t} MATCH ?1
                      ORDER BY bm25({t}), node_id LIMIT ?2"
                );
                let rows: Vec<(String,)> = c.all(&sql, params![expr.as_str(), fetch])?;
                let vis: BTreeMap<String, String> =
                    visible(c)?.into_iter().map(|e| (e.id, e.path)).collect();
                Ok((rows, vis))
            })
            .map_err(err)?;
        type Row = (String, String, String, f64);
        let parse = |(j,): &(String,)| serde_json::from_str::<Row>(j).ok();
        Ok(rows
            .iter()
            .filter_map(parse)
            .filter_map(|(id, title, snippet, rank)| {
                let url = base.page(vis.get(&id)?);
                let kind = self.kind().into();
                let score = score(rank);
                Some(Hit {
                    kind,
                    id,
                    title,
                    snippet,
                    url,
                    score,
                })
            })
            .take(limit)
            .collect())
    }
}
