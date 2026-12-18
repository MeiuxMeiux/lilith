//! DS-25 `mix_list`: provider share URLs become `{provider, media}` only when the
//! provider is enabled; covers are media library paths; caps fall to the placeholder.
use lilith_plugin_content::blocks::{lower_all, render, ContentBlock, RenderCfg, SkinBlock as S};
use lilith_plugin_content::blocks::{mix_list::MixList, PLACEHOLDER};
use serde_json::{json, Value};

fn cfg(on: bool) -> RenderCfg {
    RenderCfg {
        embed_providers: if on {
            vec!["soundcloud".into()]
        } else {
            vec![]
        },
        ..RenderCfg::default()
    }
}

fn doc(bar: bool) -> Value {
    json!({"kind": "mix_list", "title": "Mixes", "bar": bar, "mixes": [
        {"title": "Late Set", "url": "https://soundcloud.com/nocturne/late-set", "length": "58:12",
         "genres": ["House", "Disco"], "cover": "/p/media/m1/768.jpg"},
        {"title": "Warm Up", "url": "https://soundcloud.com/nocturne/warm-up",
         "cover": "https://i1.sndcdn.com/artworks-1.jpg"}]})
}

#[test]
fn enabled_provider_mixes_get_a_play_button_and_no_third_party_url() {
    let h = render(&[doc(false)], &cfg(true));
    assert!(h.contains("data-island=\"mixes\""), "{h}");
    assert!(
        h.contains("data-media=\"nocturne/late-set\"")
            && h.contains("data-media=\"nocturne/warm-up\"")
    );
    assert!(
        !h.contains("soundcloud.com") && !h.contains("sndcdn"),
        "{h}"
    );
    assert_eq!(
        h.matches("<img").count(),
        1,
        "only the media library cover: {h}"
    );
    let S::Mixes(m) = &lower_all(&[doc(false)], &cfg(true))[0] else {
        panic!()
    };
    assert_eq!(m.items[1].cover, None);
}

#[test]
fn disabled_provider_is_a_plain_link_and_no_bar() {
    let h = render(&[doc(true)], &cfg(false));
    assert!(
        !h.contains("data-island") && !h.contains("li-mix-play"),
        "{h}"
    );
    assert!(
        h.contains("href=\"https://soundcloud.com/nocturne/late-set\""),
        "{h}"
    );
    let parse = |v: &Value| match ContentBlock::parse(v) {
        Some(ContentBlock::MixList(m)) => m,
        other => panic!("{other:?}"),
    };
    let m: MixList = parse(&doc(true));
    assert!(!m.wants_bar(&cfg(false)) && m.wants_bar(&cfg(true)));
    assert!(!parse(&doc(false)).wants_bar(&cfg(true)));
}

#[test]
fn round_trips_and_caps() {
    let v = json!({"kind": "mix_list", "mixes": [{"title": "A", "url": "https://x.test/a"}]});
    let b = ContentBlock::parse(&v).unwrap();
    assert_eq!(
        serde_json::to_value(&b).unwrap(),
        v,
        "absent fields stay absent"
    );
    let empty = json!({"kind": "mix_list", "mixes": []});
    assert_eq!(
        render(&[empty], &cfg(true)),
        format!("<p>{PLACEHOLDER}</p>")
    );
    let ContentBlock::MixList(m) = ContentBlock::parse(&doc(false)).unwrap() else {
        panic!()
    };
    let md = m.markdown();
    assert!(
        md.starts_with("## Mixes\n\n- Late Set (58:12) — House, Disco\n- Warm Up"),
        "{md}"
    );
}
