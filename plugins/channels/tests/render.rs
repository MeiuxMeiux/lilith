//! Capability degradation: the same reply on a rich platform and on a plain one.

use lilith_plugin_channels::split::{split, strip_markup};
use lilith_plugin_channels::{pick, render, Caps, Image, Menu, Peer, Reply};

fn peer() -> Peer {
    Peer {
        id: "p1".into(),
        group: false,
    }
}

fn rich() -> Caps {
    Caps {
        attachments: true,
        buttons: true,
        groups: true,
        initiate_dm: true,
        markup: true,
        max_text: 4096,
    }
}

fn reply(n: usize) -> Reply {
    Reply {
        text: "Pick a *candle* for `Nocturne`:".into(),
        choices: (1..=n).map(|i| format!("Scent {i}")).collect(),
        images: vec![Image {
            media_key: "media/sha256/aa/x".into(),
            mime: "image/png".into(),
            url: "https://nocturne.example/m/x.png".into(),
        }],
        ..Reply::default()
    }
}

#[test]
fn rich_platform_gets_buttons_attachments_and_markup() {
    let (out, menu) = render(&reply(3), rich(), &peer());
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].text, "Pick a *candle* for `Nocturne`:");
    assert_eq!(out[0].buttons, ["Scent 1", "Scent 2", "Scent 3"]);
    assert_eq!(out[0].attachments[0].media_key, "media/sha256/aa/x");
    assert_eq!(
        menu,
        Menu {
            offset: 0,
            count: 3,
            more: false
        }
    );
}

#[test]
fn plain_platform_degrades_every_capability() {
    let (out, menu) = render(&reply(11), Caps::default(), &peer());
    let t = &out[0].text;
    assert!(
        t.starts_with("Pick a candle for Nocturne:\n1. Scent 1\n"),
        "{t}"
    );
    assert!(
        t.contains("9. Scent 9\n0. More\nReply with a number."),
        "{t}"
    );
    assert!(
        t.ends_with("Picture: https://nocturne.example/m/x.png"),
        "{t}"
    );
    assert!(out[0].buttons.is_empty() && out[0].attachments.is_empty());
    assert!(menu.more && menu.count == 9);
    assert_eq!(pick(menu, " #3. "), Some(Some(2)));
    assert_eq!(pick(menu, "0"), Some(None));
    assert_eq!(pick(menu, "10"), None);
    assert_eq!(pick(menu, "three"), None);
    // Page two: offset moves, buttons get a More on rich platforms only when more remain.
    let (out2, m2) = render(
        &Reply {
            page: 1,
            ..reply(11)
        },
        rich(),
        &peer(),
    );
    assert_eq!((m2.offset, m2.count, m2.more), (9, 2, false));
    assert_eq!(out2[0].buttons, ["Scent 10", "Scent 11"]);
}

#[test]
fn long_text_splits_on_boundaries_buttons_on_last_part() {
    let caps = Caps {
        buttons: true,
        attachments: true,
        max_text: 40,
        ..Caps::default()
    };
    let r = Reply {
        text: "First paragraph is short.\n\nSecond paragraph runs a little longer than forty."
            .into(),
        choices: vec!["Yes".into()],
        images: reply(0).images,
        ..Reply::default()
    };
    let (out, _) = render(&r, caps, &peer());
    assert!(out.len() >= 2);
    assert!(out.iter().all(|m| m.text.chars().count() <= 40));
    assert_eq!(out[0].text, "First paragraph is short.");
    assert_eq!(out[0].attachments.len(), 1);
    assert!(out[..out.len() - 1].iter().all(|m| m.buttons.is_empty()));
    assert_eq!(out.last().unwrap().buttons, ["Yes"]);
}

#[test]
fn split_and_strip_edges() {
    assert!(split("   ", 10).is_empty());
    assert_eq!(split("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    assert_eq!(split("one two three", 0), ["one two three"]);
    assert_eq!(split("héllo wörld ñandú", 6), ["héllo", "wörld", "ñandú"]);
    assert_eq!(strip_markup("a *b* c `d` and 2*3"), "a b c d and 2*3");
    assert_eq!(strip_markup("*multi\nline*"), "*multi\nline*");
}
