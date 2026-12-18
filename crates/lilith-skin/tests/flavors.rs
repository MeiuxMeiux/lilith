//! DS-24 flavor gallery: picks row first, live same-origin inert thumbnails, real
//! buttons only (no generate button), escaping, and caps rendering only the title.
use lilith_skin::render::{skin_id_ok, Block, Flavor, FlavorGallery, MAX_FLAVORS};

fn flavor(id: &str, pick: bool) -> Flavor {
    Flavor {
        id: id.into(),
        name: format!("Nocturne {id} <x>"),
        idea: Some("Gold on black".into()),
        note: None,
        pick,
    }
}

fn gallery(items: Vec<Flavor>) -> FlavorGallery {
    FlavorGallery {
        title: Some("Flavors".into()),
        items,
    }
}

#[test]
fn strip_has_live_lazy_inert_thumbnails_and_try_buttons() {
    let b = Block::Flavors(gallery(vec![flavor("dusk", true), flavor("ember", false)]));
    assert!(b.has_island());
    let h = b.html();
    assert!(h.contains("data-island=\"flavors\""), "{h}");
    assert!(
        h.contains("<iframe src=\"/?skin=dusk\" loading=\"lazy\""),
        "{h}"
    );
    assert!(h.contains("inert") && h.contains("tabindex=\"-1\""), "{h}");
    assert!(
        h.contains("Our picks") && h.contains("&lt;x&gt;") && !h.contains("<x>"),
        "{h}"
    );
    assert_eq!(h.matches("class=\"li-flavor-try\"").count(), 3, "{h}");
    assert!(!h.to_lowercase().contains("generate"), "{h}");
    assert!(!h.contains("<input") && !h.contains("<select"), "{h}");
}

#[test]
fn no_picks_no_picks_row() {
    let h = Block::Flavors(gallery(vec![flavor("dusk", false)])).html();
    assert!(!h.contains("Our picks"), "{h}");
}

#[test]
fn bad_ids_duplicates_and_caps_render_only_the_title() {
    for items in [
        vec![flavor("Dusk", false)],
        vec![flavor("-x", false)],
        vec![flavor("a\"onload=1", false)],
        vec![flavor("dusk", false), flavor("dusk", false)],
        vec![],
        (0..=MAX_FLAVORS)
            .map(|i| flavor(&format!("f{i}"), false))
            .collect(),
    ] {
        let b = Block::Flavors(gallery(items));
        assert!(!b.has_island());
        assert_eq!(b.html(), "<h2>Flavors</h2>");
    }
    assert!(skin_id_ok("after-hours") && !skin_id_ok("") && !skin_id_ok("a/b"));
}
