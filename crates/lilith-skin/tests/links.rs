//! W6-07a `Links` block: golden HTML, href guard, caps, escaping, serde shape.
use lilith_skin::render::{
    Block, LinkItem, LinksError, LINKS_MAX_ITEMS, LINKS_MAX_LABEL, LINKS_MAX_NOTE,
};

fn it(label: &str, href: &str, note: Option<&str>) -> LinkItem {
    LinkItem {
        label: label.into(),
        href: href.into(),
        note: note.map(Into::into),
    }
}
fn links(title: Option<&str>, items: Vec<LinkItem>) -> Block {
    Block::Links {
        title: title.map(Into::into),
        items,
    }
}

#[test]
fn golden_three_items() {
    let b = links(
        Some("Find Nocturne"),
        vec![
            it("Shop", "/shop", None),
            it("Blog", "https://blog.nocturne.test/", Some("Weekly notes")),
            it("Write us", "mailto:hi@nocturne.test", None),
        ],
    );
    let want = "<nav class=\"li-links\" aria-label=\"Find Nocturne\"><h2>Find Nocturne</h2><ul>\
<li data-reveal><a class=\"li-link\" href=\"/shop\" rel=\"noopener\">Shop</a></li>\
<li data-reveal><a class=\"li-link\" href=\"https://blog.nocturne.test/\" rel=\"noopener nofollow ugc\">Blog</a> <span class=\"li-link-note\">Weekly notes</span></li>\
<li data-reveal><a class=\"li-link\" href=\"mailto:hi@nocturne.test\" rel=\"noopener nofollow ugc\">Write us</a></li>\
</ul></nav>";
    assert_eq!(b.html(), want);
    assert_eq!(b.links_render().unwrap().dropped, 0);
    let untitled = links(None, vec![it("Shop", "/shop", None)]);
    assert!(untitled
        .html()
        .starts_with("<nav class=\"li-links\" aria-label=\"Links\"><ul>"));
}

#[test]
fn bad_hrefs_dropped_and_counted() {
    let bad = [
        "javascript:alert(1)",
        " JaVaScRiPt:alert(1)",
        "data:text/html,<script>x</script>",
        "//evil.test/x",
        "/%2F/evil.test",
        "%6A%61vascript:alert(1)",
        "java%0Ascript:alert(1)",
        "https://ok.test@evil.test/",
        "\\\\evil.test",
        "",
    ];
    let mut items: Vec<LinkItem> = bad.iter().map(|h| it("x", h, None)).collect();
    items.push(it("ok", "/ok", None));
    let r = links(None, items).links_render().unwrap();
    assert_eq!(r.dropped, bad.len());
    assert_eq!(r.html.matches("<li data-reveal>").count(), 1);
    let low = r.html.to_lowercase();
    for s in ["javascript", "data:", "evil.test", "%6a", "%0a"] {
        assert!(!low.contains(s), "{s}: {}", r.html);
    }
}

#[test]
fn caps_are_typed_errors_not_truncation() {
    let ok = |n: usize| vec![it("a", "/a", None); n];
    assert_eq!(links(None, ok(LINKS_MAX_ITEMS)).validate_links(), Ok(()));
    let over = links(None, ok(LINKS_MAX_ITEMS + 1));
    let count = LINKS_MAX_ITEMS + 1;
    assert_eq!(
        over.validate_links(),
        Err(LinksError::TooManyItems { count })
    );
    assert_eq!(over.html(), "");
    assert_eq!(over.links_render().unwrap().dropped, count);

    let label = "é".repeat(LINKS_MAX_LABEL);
    let mut items = vec![it(&label, "/a", Some(&"n".repeat(LINKS_MAX_NOTE)))];
    assert_eq!(links(Some(&label), items.clone()).validate_links(), Ok(()));
    items.push(it(&format!("{label}x"), "/a", None));
    let err = LinksError::LabelTooLong { item: 1, chars: 81 };
    assert_eq!(links(None, items).validate_links(), Err(err));
    let note = Some("n".repeat(LINKS_MAX_NOTE + 1));
    let b = links(None, vec![it("a", "/a", note.as_deref())]);
    let err = LinksError::NoteTooLong {
        item: 0,
        chars: 141,
    };
    assert_eq!(b.validate_links(), Err(err));
    assert_eq!(b.html(), "");
    let t = "t".repeat(LINKS_MAX_LABEL + 1);
    let err = LinksError::TitleTooLong { chars: 81 };
    assert_eq!(links(Some(&t), vec![]).validate_links(), Err(err));
    let b = links(None, vec![it(" ", "/a", None)]);
    assert_eq!(b.validate_links(), Err(LinksError::EmptyLabel { item: 0 }));
    assert_eq!(
        Block::Paragraph { text: "p".into() }.validate_links(),
        Ok(())
    );
}

#[test]
fn label_note_title_escape() {
    let evil = "<b>&\"'</b>";
    let h = links(Some(evil), vec![it(evil, "/a?x=1&y=\"2\"", Some(evil))]).html();
    let e = "&lt;b&gt;&amp;&quot;&#x27;&lt;/b&gt;";
    assert!(
        h.contains(&format!("aria-label=\"{e}\"><h2>{e}</h2>")),
        "{h}"
    );
    assert!(h.contains(&format!("rel=\"noopener\">{e}</a>")), "{h}");
    assert!(
        h.contains(&format!("<span class=\"li-link-note\">{e}</span>")),
        "{h}"
    );
    assert!(!h.contains("<b>") && !h.contains("y=\"2"));
}

#[test]
fn serde_round_trip_golden() {
    let b = links(
        Some("Find"),
        vec![
            it("Shop", "/shop", None),
            it("Blog", "https://b.test/", Some("n")),
        ],
    );
    let want = r#"{"kind":"links","title":"Find","items":[{"label":"Shop","href":"/shop","note":null},{"label":"Blog","href":"https://b.test/","note":"n"}]}"#;
    let json = serde_json::to_string(&b).unwrap();
    assert_eq!(json, want);
    assert_eq!(serde_json::from_str::<Block>(&json).unwrap(), b);
    let short = r#"{"kind":"links","items":[{"label":"Shop","href":"/shop"}]}"#;
    let want = links(None, vec![it("Shop", "/shop", None)]);
    assert_eq!(serde_json::from_str::<Block>(short).unwrap(), want);
}
