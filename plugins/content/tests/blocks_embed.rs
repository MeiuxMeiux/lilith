//! DS-05: provider embeds. An enabled provider's share URL is a click-to-load facade
//! (no third-party URL anywhere in the page); a disabled or unknown one is a plain link;
//! the CSP frame origins are exactly the enabled providers'.
use lilith_plugin_content::blocks::embed_providers::{
    frame_origins, media, player, provider, PROVIDERS,
};
use lilith_plugin_content::blocks::{facade, render, RenderCfg};
use serde_json::json;

fn cfg(on: &[&str]) -> RenderCfg {
    RenderCfg {
        embed_providers: on.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

fn one(url: &str, on: &[&str]) -> String {
    render(
        &[json!({"kind": "embed", "url": url, "title": "Night <set>"})],
        &cfg(on),
    )
}

const SC: &str = "https://soundcloud.com/nocturne/night-set-01";

#[test]
fn enabled_provider_is_a_facade_with_no_third_party_url() {
    let h = one(SC, &["soundcloud"]);
    assert!(h.contains("data-island=\"embed\""), "{h}");
    assert!(h.contains("data-provider=\"soundcloud\""), "{h}");
    assert!(h.contains("data-media=\"nocturne/night-set-01\""), "{h}");
    assert!(h.contains("<button type=\"button\""), "{h}");
    assert!(h.contains("Night &lt;set&gt;"), "{h}");
    for bad in [
        "http",
        "soundcloud.com",
        "<iframe",
        "<img",
        "<script",
        "src=",
    ] {
        assert!(!h.contains(bad), "{bad} in {h}");
    }
}

#[test]
fn unknown_or_disabled_provider_is_a_plain_link() {
    for (url, on) in [
        (SC, &[][..]),
        (SC, &["youtube"][..]),
        ("https://evil.nocturne.test/nocturne/x", &["soundcloud"][..]),
        ("https://soundcloud.com.evil.test/a/b", &["soundcloud"][..]),
        ("https://soundcloud.com/a/b/c/d", &["soundcloud"][..]),
    ] {
        let h = one(url, on);
        assert!(!h.contains("data-island"), "{url}: {h}");
        assert!(h.contains("<a "), "{url}: {h}");
    }
    assert!(!one("javascript:alert(1)", &["soundcloud"]).contains("javascript:"));
}

#[test]
fn share_urls_map_to_typed_media() {
    let all: Vec<&str> = PROVIDERS.iter().map(|p| p.id).collect();
    let c = cfg(&all);
    let cases = [
        (SC, Some(("soundcloud", "nocturne/night-set-01"))),
        (
            "https://m.soundcloud.com/nocturne/sets/live",
            Some(("soundcloud", "nocturne/sets/live")),
        ),
        (
            "https://www.youtube.com/watch?v=abcDEF12_-9&t=3",
            Some(("youtube", "abcDEF12_-9")),
        ),
        (
            "https://youtu.be/abcDEF12_-9",
            Some(("youtube", "abcDEF12_-9")),
        ),
        ("https://youtu.be/short", None),
        (
            "https://www.mixcloud.com/nocturne/late-show/",
            Some(("mixcloud", "nocturne/late-show")),
        ),
        (
            "https://open.spotify.com/intl-de/track/4uLU6hMCjMI75M1A2tKUQC",
            Some(("spotify", "track/4uLU6hMCjMI75M1A2tKUQC")),
        ),
        ("https://open.spotify.com/user/x", None),
        (
            "https://bandcamp.com/EmbeddedPlayer/album=123/size=large/",
            Some(("bandcamp", "album=123")),
        ),
        ("https://bandcamp.com/EmbeddedPlayer/album=x1/", None),
        ("https://soundcloud.com/a%22/b", None),
    ];
    for (url, want) in cases {
        let got = facade(url, &c);
        assert_eq!(got.as_ref().map(|(p, m)| (*p, m.as_str())), want, "{url}");
    }
}

#[test]
fn players_and_frame_origins_come_from_the_registry() {
    let sc = provider("soundcloud").unwrap();
    let p = player(sc, "nocturne/night-set-01");
    assert!(p.starts_with("https://w.soundcloud.com/player/?url=https%3A%2F%2Fsoundcloud.com%2Fnocturne%2Fnight-set-01&"), "{p}");
    for pr in PROVIDERS {
        assert!(player(pr, "a/b").starts_with(pr.frame), "{}", pr.id);
        assert!(media(pr, "x", "/").is_none(), "{}", pr.id);
    }
    assert_eq!(frame_origins(&["soundcloud"]), ["https://w.soundcloud.com"]);
    assert_eq!(
        frame_origins(&["nope", "youtube"]),
        ["https://www.youtube-nocookie.com"]
    );
    assert!(frame_origins::<&str>(&[]).is_empty());
}

#[test]
fn site_island_player_urls_match_the_registry() {
    // ui/site-islands/embed.js builds the player after the click; both read these vectors.
    let raw = include_str!("../../../ui/site-islands/test/embed-vectors.json");
    let vectors: Vec<(String, String, String)> = serde_json::from_str(raw).unwrap();
    assert_eq!(vectors.len(), 6);
    for (id, m, url) in vectors {
        assert_eq!(player(provider(&id).unwrap(), &m), url, "{id} {m}");
    }
}
