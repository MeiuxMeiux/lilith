//! DOGFOOD-03: every rendered page has exactly one `<h1>`. A page whose blocks render none
//! (no hero, no level-1 heading) gets its title as the leading `<h1>`.
mod common;
use common::*;
use lilith_skin::render::{Block, Page, Renderer, Site, PAGE_TEMPLATE};

fn render(title: &str, blocks: Vec<Block>) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new(
        "Nocturne",
        "https://nocturne.test/",
        "/assets/islands.abc123.js",
    )
    .unwrap();
    let r = Renderer::new(&e, site, 4);
    let page = Page {
        path: "/x".into(),
        title: title.into(),
        blocks,
        ..Page::default()
    };
    r.render(&page).unwrap().to_string()
}

fn main_of(h: &str) -> &str {
    &h[h.find("motion-reveal\">").unwrap() + 15..h.find("</main>").unwrap()]
}

fn heading(level: u8, text: &str) -> Block {
    Block::Heading {
        level,
        text: text.into(),
    }
}

#[test]
fn a_hero_page_keeps_its_own_single_h1() {
    let hero = Block::Hero {
        title: "Focus after dark".into(),
        text: "Calm.".into(),
        cta: None,
    };
    let h = render("Home", vec![hero, heading(2, "More")]);
    assert_eq!(h.matches("<h1").count(), 1, "{h}");
    assert!(main_of(&h).starts_with(
        "<section class=\"li-hero\" data-island=\"motion-scroll\"><h1>Focus after dark</h1>"
    ));
}

#[test]
fn a_plain_page_leads_with_its_title_as_h1() {
    let blocks = vec![heading(2, "Simple plans."), heading(3, "Free")];
    let h = render("Pricing", blocks);
    assert_eq!(h.matches("<h1").count(), 1, "{h}");
    assert!(main_of(&h).starts_with("<h1>Pricing</h1><h2>"), "{h}");
}

#[test]
fn a_level_one_heading_anywhere_counts_and_the_title_is_escaped() {
    let h = render("About", vec![heading(2, "Intro"), heading(1, "Our story")]);
    assert_eq!(h.matches("<h1").count(), 1, "{h}");
    assert!(!main_of(&h).contains("<h1>About</h1>"));
    let fx = Block::TextFx {
        text: "Glow".into(),
        effect: "nope".into(),
        seed: None,
        level: 1,
    };
    assert_eq!(render("Fx", vec![fx]).matches("<h1").count(), 1);
    let h = render("<b>&</b>", vec![]);
    assert!(
        main_of(&h).starts_with("<h1>&lt;b&gt;&amp;&lt;/b&gt;</h1>"),
        "{h}"
    );
}

#[test]
fn a_post_page_keeps_only_its_post_header_h1() {
    use lilith_skin::render::posts::{PostBlock, PostCard, PostPage};
    let card = PostCard {
        title: "Nocturne note".into(),
        ..PostCard::default()
    };
    let p = Box::new(PostPage {
        card,
        ..PostPage::default()
    });
    let blocks = vec![
        Block::Posts(PostBlock::Head(p.clone())),
        heading(2, "Body"),
        Block::Posts(PostBlock::Foot(p)),
    ];
    let h = render("Nocturne note", blocks);
    assert_eq!(h.matches("<h1").count(), 1, "{h}");
    assert!(
        main_of(&h).starts_with("<header class=\"li-post-head\"><h1>"),
        "{h}"
    );
}
