//! W4-10 lilith-search: sanitiser, registry merge/rank/filter, versioned live table.

use std::sync::Arc;

use lilith_search::{versioned, Expr, Hit, Rebuilt, Result, Search, Searchable, Sink};
use lilith_store::Store;

struct Fake(&'static str, Vec<(&'static str, f64)>);

impl Searchable for Fake {
    fn kind(&self) -> &'static str {
        self.0
    }
    fn index(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn remove(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn rebuild(&self, sink: &mut dyn Sink) -> Result<()> {
        let (kind, version, rows) = (self.0.into(), 2, self.1.len());
        sink.rebuilt(Rebuilt {
            kind,
            version,
            rows,
        });
        Ok(())
    }
    fn query(&self, _: &Expr, limit: usize) -> Result<Vec<Hit>> {
        let hit = |(id, score): &(&str, f64)| Hit {
            kind: self.0.into(),
            id: (*id).into(),
            title: format!("Nocturne {id}"),
            snippet: String::new(),
            url: format!("/{id}"),
            score: *score,
        };
        Ok(self.1.iter().take(limit).map(hit).collect())
    }
}

fn reg() -> Search {
    Search::new()
        .with(Arc::new(Fake("content", vec![("a", 3.0), ("b", 1.0)])))
        .with(Arc::new(Fake("comments", vec![("x", 2.0), ("y", 0.5)])))
}

#[test]
fn expr_quotes_every_term_and_drops_bare_syntax() {
    let e = Expr::parse("\"*NEAR( night OR \"owl\"").unwrap();
    assert_eq!(e.as_str(), r#""""*NEAR(" "night" "OR" """owl""""#);
    assert!(Expr::parse("\" * ( ) ^ :").is_none());
    assert!(Expr::parse("   ").is_none());
    let long = "word ".repeat(100);
    assert_eq!(
        Expr::parse(&long).unwrap().as_str().matches("word").count(),
        8
    );
}

#[test]
fn merges_by_score_and_filters_kinds() {
    let r = reg();
    let ids = |h: Vec<Hit>| h.into_iter().map(|h| h.id).collect::<Vec<_>>();
    let all = r.query("night", &["content", "comments"], 50).unwrap();
    assert_eq!(ids(all), ["a", "x", "b", "y"]);
    let one = r.query("night", &["comments"], 50).unwrap();
    assert_eq!(ids(one), ["x", "y"]);
    assert_eq!(
        ids(r.query("night", &["content", "comments"], 2).unwrap()),
        ["a", "x"]
    );
    assert!(r.query("((", &["content"], 50).unwrap().is_empty());
    let mut out: Vec<Rebuilt> = Vec::new();
    r.rebuild(&["comments"], &mut out).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, "comments");
}

#[test]
fn live_version_is_the_highest_table_and_ignores_shadows() {
    let s = Store::memory("search-versioned").unwrap();
    s.write(|c| {
        assert_eq!(versioned::live(c, "nocturne_fts")?, None);
        for n in [1, 3, 2] {
            let t = versioned::table("nocturne_fts", n);
            c.execute(&format!("CREATE VIRTUAL TABLE {t} USING fts5(body)"), [])?;
        }
        c.execute("CREATE TABLE nocturne_ftsx_9 (a)", [])?;
        assert_eq!(versioned::live(c, "nocturne_fts")?, Some(3));
        Ok(())
    })
    .unwrap();
}
