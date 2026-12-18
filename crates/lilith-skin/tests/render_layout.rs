//! Golden HTML for the layout variants: columns (depth cap), hero, islands in columns.
use lilith_skin::render::{Block, Link, MAX_DEPTH};

fn golden(b: Block, want: &str) {
    assert_eq!(b.html(), want);
    assert_eq!(b.html(), b.html());
}

#[test]
fn columns_nest_to_a_cap() {
    let p = Block::Paragraph {
        text: "deep".into(),
    };
    golden(
        Block::Columns {
            columns: vec![vec![p.clone()], vec![]],
        },
        "<div class=\"li-columns\"><div class=\"li-col\"><p>deep</p></div><div class=\"li-col\"></div></div>",
    );
    let mut b = p;
    for _ in 0..MAX_DEPTH {
        b = Block::Columns {
            columns: vec![vec![b]],
        };
    }
    assert!(b.html().contains("<p>deep</p>"));
    let deeper = Block::Columns {
        columns: vec![vec![b]],
    }
    .html();
    assert!(!deeper.contains("deep") && deeper.starts_with("<div class=\"li-columns\">"));
}

#[test]
fn hero_with_and_without_cta() {
    let hero = |cta: Option<Link>, text: &str| Block::Hero {
        title: "Welcome <b>".into(),
        text: text.into(),
        cta,
    };
    let go = |h: &str| {
        Some(Link {
            label: "Go".into(),
            href: h.into(),
        })
    };
    golden(
        hero(go("/start"), "Hello"),
        "<section class=\"li-hero\" data-island=\"motion-scroll\"><h1>Welcome &lt;b&gt;</h1><p>Hello</p><a class=\"li-cta\" href=\"/start\">Go</a></section>",
    );
    golden(
        hero(go("/\\evil.test"), ""),
        "<section class=\"li-hero\" data-island=\"motion-scroll\"><h1>Welcome &lt;b&gt;</h1><span class=\"li-cta\">Go</span></section>",
    );
    golden(
        hero(None, ""),
        "<section class=\"li-hero\" data-island=\"motion-scroll\"><h1>Welcome &lt;b&gt;</h1></section>",
    );
}

#[test]
fn island_inside_columns_is_detected() {
    let isl = Block::Island {
        name: "poll".into(),
        text: "Vote".into(),
    };
    assert!(Block::Columns {
        columns: vec![vec![isl]]
    }
    .has_island());
}
