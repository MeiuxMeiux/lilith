mod common;
use common::*;
use lilith_skin::render::{Block, Page, Renderer, Site, PAGE_TEMPLATE};

fn site() -> Site {
    Site::new("N", "https://nocturne.test", "/assets/islands.h.js").unwrap()
}
fn render(blocks: Vec<Block>) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let pg = Page {
        path: "/x".into(),
        title: "<i>t</i>".into(),
        blocks,
        ..Page::default()
    };
    r.render(&pg).unwrap().to_string()
}

#[test]
fn xss_corpus_is_escaped_or_dropped() {
    let evil = "<script>alert(1)</script><img src=x onerror=alert(1)>\"'><svg/onload=alert(1)>";
    let h = render(vec![
        Block::Heading {
            level: 9,
            text: evil.into(),
        },
        Block::Paragraph { text: evil.into() },
        Block::List {
            ordered: true,
            items: vec![evil.into()],
        },
        Block::Quote {
            text: evil.into(),
            cite: Some(evil.into()),
        },
        Block::Image {
            src: "javascript:alert(1)".into(),
            alt: evil.into(),
        },
        Block::Image {
            src: "data:text/html,<script>".into(),
            alt: "a".into(),
        },
        Block::Image {
            src: "https://evil.test/x.png".into(),
            alt: "a".into(),
        },
        Block::Cta {
            label: evil.into(),
            href: "jav\tascript:alert(1)".into(),
        },
        Block::Cta {
            label: "a".into(),
            href: " JaVaScRiPt:alert(1)".into(),
        },
        Block::Cta {
            label: "b".into(),
            href: "vbscript:x".into(),
        },
        Block::Cta {
            label: "c".into(),
            href: "data:text/html;base64,AA".into(),
        },
        Block::Cta {
            label: "d".into(),
            href: "//evil.test".into(),
        },
        Block::Cta {
            label: "e".into(),
            href: "\"><script>x</script>".into(),
        },
        Block::Island {
            name: "x\" onmouseover=\"a".into(),
            text: evil.into(),
        },
    ]);
    let body = &h[h.find("motion-reveal\">").unwrap() + 15..h.find("</main>").unwrap()];
    assert!(!body.contains("<script") && !body.contains("<svg") && !body.contains("<img src=x"));
    assert!(!body.contains("onerror=alert(1)>") || body.contains("&lt;img"));
    for bad in [
        "javascript:",
        "vbscript:",
        "data:",
        "evil.test",
        "onmouseover",
    ] {
        assert!(
            !body
                .to_lowercase()
                .replace("jav\tascript", "javascript")
                .contains(&format!("=\"{bad}")),
            "{bad}"
        );
        assert!(
            !body.contains(&format!("href=\"{bad}")) && !body.contains(&format!("src=\"{bad}"))
        );
    }
    assert!(
        !body.contains("href=\"jav")
            && !body.contains("href=\" jav")
            && !body.contains("href=\"//")
    );
    assert!(!body.contains("data-island"));
    assert!(
        h.contains("<title>&lt;i&gt;t&lt;&#x2f;i&gt;</title>") || h.contains("<title>&lt;i&gt;t"),
        "{h}"
    );
}

#[test]
fn good_links_survive() {
    let h = render(vec![
        Block::Cta {
            label: "a".into(),
            href: "https://ok.test/p?q=1&r=2".into(),
        },
        Block::Cta {
            label: "b".into(),
            href: "mailto:hi@ok.test".into(),
        },
        Block::Cta {
            label: "c".into(),
            href: "/pricing#x".into(),
        },
        Block::Image {
            src: "/media/a.png".into(),
            alt: "A".into(),
        },
    ]);
    assert!(h.contains("href=\"https://ok.test/p?q=1&amp;r=2\""));
    assert!(h.contains("href=\"mailto:hi@ok.test\"") && h.contains("href=\"/pricing#x\""));
    assert!(h.contains("<img src=\"/media/a.png\" alt=\"A\""));
}
