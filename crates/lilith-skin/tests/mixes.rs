//! DS-25 mix cards: our own covers only, a facade-style play button carrying
//! `{provider, media}`, typed lengths and chips, caps, and the island/bar attributes.
use lilith_skin::render::{Block, Mix, MixList, MAX_GENRES, MAX_MIXES};

fn mix(title: &str) -> Mix {
    Mix {
        title: title.into(),
        length: Some("1:02:33".into()),
        genres: vec!["House".into(), " Disco ".into()],
        cover: Some("/p/media/abc123/768.jpg".into()),
        provider: Some("soundcloud".into()),
        media: Some("nocturne/late-set".into()),
        href: None,
    }
}

fn list(items: Vec<Mix>, bar: bool) -> MixList {
    MixList {
        title: Some("Mixes".into()),
        bar,
        items,
    }
}

#[test]
fn cards_carry_only_our_cover_and_a_typed_play_button() {
    let h = Block::Mixes(list(vec![mix("Late <Set>")], false)).html();
    assert!(
        h.contains("data-island=\"mixes\"") && !h.contains("data-bar"),
        "{h}"
    );
    assert!(h.contains("<img src=\"/p/media/abc123/768.jpg\""), "{h}");
    assert!(
        h.contains("data-provider=\"soundcloud\" data-media=\"nocturne/late-set\""),
        "{h}"
    );
    assert!(h.contains("aria-label=\"Play: Late &lt;Set&gt;\""), "{h}");
    assert!(
        h.contains("data-genres=\"house|disco\"") && h.contains("<li>Disco</li>"),
        "{h}"
    );
    assert!(
        h.contains("<span class=\"li-mix-len\">1:02:33</span>"),
        "{h}"
    );
    assert!(!h.contains("soundcloud.com") && !h.contains("<iframe") && !h.contains("<script"));
    assert!(Block::Mixes(list(vec![mix("a")], true))
        .html()
        .contains(" data-bar"));
}

#[test]
fn foreign_covers_bad_lengths_and_bad_refs_fall_back() {
    let mut m = mix("nocturne");
    m.cover = Some("https://i1.sndcdn.com/artworks-x.jpg".into());
    m.length = Some("1h 2m".into());
    m.media = Some("../x y".into());
    m.href = Some("javascript:alert(1)".into());
    let h = Block::Mixes(list(vec![m.clone()], false)).html();
    assert!(
        !h.contains("sndcdn")
            && !h.contains("<img")
            && h.contains("li-mix-mono\" aria-hidden=\"true\">N<")
    );
    assert!(!h.contains("li-mix-len") && !h.contains("li-mix-play") && !h.contains("javascript"));
    assert!(!h.contains("data-island"), "nothing live, no island: {h}");
    for bad in [
        "/p/media/../x/1.jpg",
        "/p/media/a/..",
        "/p/media/a/.x",
        "/p/media/a",
        "//evil/p/media/a/b",
    ] {
        m.cover = Some(bad.into());
        assert!(
            !Block::Mixes(list(vec![m.clone()], false))
                .html()
                .contains("<img"),
            "{bad}"
        );
    }
    m.href = Some("https://example.test/set".into());
    let h = Block::Mixes(list(vec![m], false)).html();
    assert!(
        h.contains("<a class=\"li-mix-link\" href=\"https://example.test/set\""),
        "{h}"
    );
}

#[test]
fn over_cap_lists_render_their_title_only() {
    let many = list(
        (0..=MAX_MIXES).map(|i| mix(&format!("m{i}"))).collect(),
        false,
    );
    assert_eq!(Block::Mixes(many).html(), "<h2>Mixes</h2>");
    let mut m = mix("chips");
    m.genres = (0..=MAX_GENRES).map(|i| format!("g{i}")).collect();
    assert!(!Block::Mixes(list(vec![m], false)).has_island());
    assert_eq!(Block::Mixes(list(vec![], false)).html(), "<h2>Mixes</h2>");
    assert!(Block::Mixes(list(vec![mix("ok")], false)).has_island());
}

#[test]
fn data_filter_marks_lists_that_get_a_genre_row() {
    let two = list(vec![mix("A")], false);
    assert!(two.filters() && Block::Mixes(two).html().contains(" data-filter"));
    let mut one = mix("B");
    one.genres = vec!["House".into(), " house ".into()];
    let one = list(vec![one], false);
    assert!(
        !one.filters() && !Block::Mixes(one).html().contains("data-filter"),
        "one distinct key: no row"
    );
    let mut dead = mix("C");
    dead.provider = None;
    assert!(!list(vec![dead], false).filters(), "no island, no row");
}
