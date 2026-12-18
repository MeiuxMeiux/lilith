//! The embed provider registry (DS-05): which share URLs a provider owns, the typed
//! media ref taken from one, the player URL built from that ref, and the frame origins
//! the CSP must allow. A page carries only `{provider, media}`; the player URL is built
//! after the visitor clicks (the site island mirrors [`player`], checked by a test).

/// One provider: id, share-URL hosts, and the origin its player frames from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Provider {
    pub id: &'static str,
    pub label: &'static str,
    pub hosts: &'static [&'static str],
    pub frame: &'static str,
}

/// Every known provider; admins switch each on or off.
pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "soundcloud",
        label: "SoundCloud",
        hosts: &["soundcloud.com", "www.soundcloud.com", "m.soundcloud.com"],
        frame: "https://w.soundcloud.com",
    },
    Provider {
        id: "youtube",
        label: "YouTube",
        hosts: &[
            "youtube.com",
            "www.youtube.com",
            "m.youtube.com",
            "youtu.be",
        ],
        frame: "https://www.youtube-nocookie.com",
    },
    Provider {
        id: "mixcloud",
        label: "Mixcloud",
        hosts: &["mixcloud.com", "www.mixcloud.com", "m.mixcloud.com"],
        frame: "https://player-widget.mixcloud.com",
    },
    Provider {
        id: "spotify",
        label: "Spotify",
        hosts: &["open.spotify.com"],
        frame: "https://open.spotify.com",
    },
    Provider {
        id: "bandcamp",
        label: "Bandcamp",
        hosts: &["bandcamp.com"],
        frame: "https://bandcamp.com",
    },
];

/// The provider with this id.
pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

/// The provider whose share host is `host` (already lowercased).
pub fn by_host(host: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.hosts.contains(&host))
}

fn seg_ok(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A media ref is 1..=4 safe segments joined by `/` (plus `=` for Bandcamp's `album=N`).
pub fn media_ok(m: &str) -> bool {
    let segs: Vec<&str> = m.split('/').collect();
    (1..=4).contains(&segs.len())
        && segs.iter().all(|s| match s.split_once('=') {
            Some((k, v)) => {
                matches!(k, "album" | "track")
                    && !v.is_empty()
                    && v.bytes().all(|b| b.is_ascii_digit())
            }
            None => seg_ok(s),
        })
}

/// The media ref of a share URL (`path` = everything after the host, query included).
pub fn media(p: &Provider, host: &str, path: &str) -> Option<String> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let path = path.split('#').next().unwrap_or("");
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let m = match (p.id, segs.as_slice()) {
        ("soundcloud", [u, t]) => format!("{u}/{t}"),
        ("soundcloud", [u, "sets", s]) => format!("{u}/sets/{s}"),
        ("youtube", [id]) if host == "youtu.be" => id.to_string(),
        ("youtube", ["shorts" | "embed" | "live", id]) => id.to_string(),
        ("youtube", ["watch"]) => query
            .split('&')
            .find_map(|kv| kv.strip_prefix("v="))?
            .to_string(),
        ("mixcloud", [u, s]) => format!("{u}/{s}"),
        ("spotify", [t, id] | [_, t, id])
            if matches!(
                *t,
                "track" | "album" | "playlist" | "episode" | "show" | "artist"
            ) =>
        {
            format!("{t}/{id}")
        }
        ("bandcamp", ["EmbeddedPlayer", kv, ..]) => kv.to_string(),
        _ => return None,
    };
    let youtube_ok = p.id != "youtube" || (m.len() == 11 && seg_ok(&m));
    (media_ok(&m) && youtube_ok).then_some(m)
}

/// The player URL for `media` (built only after the click; never in page HTML).
pub fn player(p: &Provider, media: &str) -> String {
    match p.id {
        "soundcloud" => format!("{}/player/?url=https%3A%2F%2Fsoundcloud.com%2F{}&auto_play=true&show_artwork=true&visual=true&sharing=false&download=false&buying=false", p.frame, media.replace('/', "%2F")),
        "youtube" => format!("{}/embed/{media}?autoplay=1", p.frame),
        "mixcloud" => format!("{}/widget/iframe/?autoplay=1&feed=%2F{}%2F", p.frame, media.replace('/', "%2F")),
        "spotify" => format!("{}/embed/{media}", p.frame),
        _ => format!("{}/EmbeddedPlayer/{media}/size=large/tracklist=false/transparent=true/", p.frame),
    }
}

/// The CSP frame origins for the enabled provider ids (unknown ids ignored, in registry order).
pub fn frame_origins<S: AsRef<str>>(enabled: &[S]) -> Vec<&'static str> {
    PROVIDERS
        .iter()
        .filter(|p| enabled.iter().any(|e| e.as_ref() == p.id))
        .map(|p| p.frame)
        .collect()
}
