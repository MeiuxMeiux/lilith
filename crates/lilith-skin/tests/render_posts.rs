//! Updates chrome: list cards with real pagination links, covers with width/height and
//! focal point (no layout shift), escaped text, unsafe links dropped, reading time,
//! prev/next, share card, feed alternate link and a valid Article JSON-LD block.
use lilith_skin::render::posts::{Cover, PostCard, PostList, PostPage};

fn card(n: u32) -> PostCard {
    PostCard {
        title: format!("Nocturne note {n} <b>"),
        href: format!("/updates/note-{n}"),
        date: "2026-12-01".into(),
        at: "2026-12-01T10:00:00Z".into(),
        excerpt: "A quiet night & a new sound.".into(),
        minutes: 3,
        tags: vec![
            ("night".into(), "/tags/night".into()),
            ("bad".into(), "javascript:x".into()),
        ],
        cover: Some(Cover {
            src: "/p/media/01M/w800".into(),
            alt: "Moon over water".into(),
            width: 800,
            height: 450,
            srcset: vec![
                ("/p/media/01M/w400".into(), 400),
                ("https://cdn.evil/x".into(), 9),
            ],
            focus: (30, 70),
        }),
    }
}

fn list(page: u32) -> PostList {
    PostList {
        title: Some("Updates".into()),
        items: vec![card(1), card(2)],
        cover: true,
        excerpt: true,
        reading_time: true,
        pages: (1..=3)
            .map(|n| {
                (
                    n,
                    if n == 1 {
                        "/updates".into()
                    } else {
                        format!("/updates?page={n}")
                    },
                )
            })
            .collect(),
        page,
    }
}

#[test]
fn list_cards_escape_and_cover_has_size() {
    let h = list(1).html();
    assert!(h.contains("Nocturne note 1 &lt;b&gt;") && !h.contains("<b>"));
    assert!(h.contains("width=\"800\" height=\"450\"") && h.contains("object-position:30% 70%"));
    assert!(h.contains("/p/media/01M/w400 400w") && !h.contains("cdn.evil"));
    assert!(h.contains("loading=\"lazy\"") && h.contains("3 min read"));
    assert!(h.contains("A quiet night &amp; a new sound."));
    assert!(h.contains("href=\"/tags/night\" rel=\"tag\"") && !h.contains("javascript:"));
    assert!(!h.contains("<script"), "no JS in the list");
}

#[test]
fn pager_links_are_real_hrefs() {
    let h = list(2).html();
    assert!(h.contains("<a href=\"/updates\" rel=\"prev\">1</a>"));
    assert!(h.contains("<span aria-current=\"page\">2</span>"));
    assert!(h.contains("<a href=\"/updates?page=3\" rel=\"next\">3</a>"));
    let one = PostList {
        pages: vec![(1, "/updates".into())],
        ..list(1)
    };
    assert!(!one.html().contains("li-post-pager"));
}

#[test]
fn toggles_and_empty_list() {
    let h = PostList {
        cover: false,
        excerpt: false,
        reading_time: false,
        ..list(1)
    }
    .html();
    assert!(!h.contains("<img") && !h.contains("min read") && !h.contains("quiet night"));
    let none = PostList {
        items: vec![],
        pages: vec![],
        ..list(1)
    }
    .html();
    assert!(none.contains("Nothing posted yet."));
}

fn page() -> PostPage {
    PostPage {
        card: card(2),
        updated_at: "2026-12-05T09:00:00Z".into(),
        updated: "2026-12-05".into(),
        prev: Some(("/updates/note-1".into(), "Older one".into())),
        next: None,
        url: "https://nocturne.example/updates/note-2".into(),
        feed: "https://nocturne.example/updates/feed.xml".into(),
        image: Some("https://nocturne.example/og/updates-note-2.png".into()),
        site: "Nocturne".into(),
    }
}

#[test]
fn post_header_and_footer() {
    let p = page();
    let h = p.header();
    assert!(h.contains("<h1>Nocturne note 2 &lt;b&gt;</h1>") && h.contains("Updated"));
    assert!(h.contains("fetchpriority=\"high\"") && h.contains("width=\"800\""));
    let same = PostPage {
        updated: "2026-12-01".into(),
        ..page()
    };
    assert!(!same.header().contains("Updated"));
    let f = p.footer();
    assert!(f.contains("<a href=\"/updates/note-1\" rel=\"prev\">Older one</a>"));
    assert!(!f.contains("rel=\"next\""));
    assert!(f.contains("https://nocturne.example/updates/note-2") && f.contains("feed.xml"));
}

#[test]
fn head_has_feed_meta_and_valid_article_ld() {
    let h = page().head();
    assert!(h.contains("rel=\"alternate\" type=\"application/rss+xml\""));
    assert!(h.contains("href=\"https://nocturne.example/updates/feed.xml\""));
    assert!(h.contains("og:type\" content=\"article") && h.contains("summary_large_image"));
    assert!(h.contains("article:tag\" content=\"night"));
    let start = h.find("application/ld+json\">").unwrap() + 21;
    let body = &h[start..h.rfind("</script>").unwrap()];
    assert!(!body.contains('<'), "data block cannot close its script");
    let v: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(v["@type"], "Article");
    assert_eq!(v["headline"], "Nocturne note 2 <b>");
    assert_eq!(v["datePublished"], "2026-12-01T10:00:00Z");
    assert_eq!(v["dateModified"], "2026-12-05T09:00:00Z");
    assert_eq!(
        v["mainEntityOfPage"],
        "https://nocturne.example/updates/note-2"
    );
    assert_eq!(v["image"], "https://nocturne.example/og/updates-note-2.png");
}
