//! W7-02 acceptance: every bucket names its rows and flags small samples; reports carry
//! their query and row count and only hashed author prefixes.

mod common;

use common::seed::seeded;
use lilith_plugin_dantalion::aggregate::{aggregate, labelled, Period, Shrink};
use lilith_plugin_dantalion::label::pass;
use lilith_plugin_dantalion::report::{csv, html, Report};
use lilith_plugin_dantalion::Lexicon;

#[test]
fn buckets_shrink_flag_small_samples_and_link_rows() {
    let (r, es) = seeded();
    let e = es.get("lantern").unwrap().unwrap();
    pass(
        &r.archive,
        "lantern",
        &es.items(&e, None).unwrap(),
        &Lexicon,
        0,
    )
    .unwrap();
    let s = Shrink {
        prior_k: 4.0,
        min_n: 3,
    };
    let b = aggregate(&es, &e, None, Period::All, s).unwrap();
    assert_eq!(b.len(), 2);
    let n = &b[0];
    assert_eq!(
        (n.community.as_str(), n.n, n.pos, n.neg),
        ("nocturne", 4, 3, 1)
    );
    assert_eq!((n.raw, n.shrunk, n.small), (0.5, 0.25, false));
    assert!(b[1].small, "vesper has one labelled item");
    assert_eq!(n.rows, "/e/lantern/items?community=nocturne&from=0&to=0");
    let weekly = aggregate(&es, &e, Some("nocturne"), Period::Day, s).unwrap();
    assert_eq!(weekly.iter().map(|b| b.n).sum::<i64>(), 4);
}

#[test]
fn reports_name_query_and_rows_and_hash_authors() {
    let (r, es) = seeded();
    let e = es.get("lantern").unwrap().unwrap();
    pass(
        &r.archive,
        "lantern",
        &es.items(&e, None).unwrap(),
        &Lexicon,
        0,
    )
    .unwrap();
    let buckets = aggregate(&es, &e, None, Period::All, Shrink::default()).unwrap();
    let items = labelled(&es, &e, None).unwrap();
    let rep = Report {
        entity: &e,
        community: None,
        period: Period::All,
        buckets: &buckets,
        items: &items,
    };
    let c = csv(&rep);
    assert!(c.starts_with("# query: entity=lantern terms=\"lantern\" community=* period=all\n# rows: 2 buckets, 5 items\n"));
    let h = html(&rep);
    for out in [&c, &h] {
        assert!(
            !out.to_lowercase().contains("lanternkeeper"),
            "no author names"
        );
    }
    let hash = items[0].0.author_hash.clone().unwrap();
    assert!(c.contains(&hash[..12]) && !c.contains(&hash));
    assert!(h.contains("rows: 2 buckets, 5 items") && !h.contains("<script"));
}
