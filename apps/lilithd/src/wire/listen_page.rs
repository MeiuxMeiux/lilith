//! W6-06b: the Listen page body (split from listen.rs at its line cap): the archive nav,
//! a note, the li-viz stage and li-player with the tracks as an escaped JSON attribute.

use super::listen::PAGE;

/// HTML-escape text and attribute values.
pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// The page body for `names` (track file names) and the kit script name, if built.
pub(crate) fn body(names: &[String], kit: Option<&str>) -> String {
    let tracks: Vec<_> = names
        .iter()
        .map(|n| {
            let title = n
                .rsplit_once('.')
                .map_or(n.as_str(), |p| p.0)
                .replace(['-', '_'], " ");
            serde_json::json!({ "src": format!("/dantalion/media/{n}"), "title": title })
        })
        .collect();
    let json = serde_json::to_string(&tracks).unwrap_or_else(|_| "[]".into());
    let note = match (names.len(), kit) {
        (_, None) => "The UI kit is not built on this server, so the player cannot start.".into(),
        (0, _) => "No tracks yet: add audio files to media/audio in the data folder.".into(),
        (n, _) => format!(
            "{n} track{} from this server's media folder.",
            if n == 1 { "" } else { "s" }
        ),
    };
    format!(
        "<header class=\"dl-top\"><nav aria-label=\"Dantalion\"><a href=\"/p/dantalion\">Archive</a>\
         <a href=\"{PAGE}\" aria-current=\"page\">Listen</a></nav></header>\
         <main class=\"dl-main\"><h1>Listen</h1><p class=\"dl-note\">{}</p>\
         <div class=\"dl-stage\"><li-viz for=\"dl-player\" src=\"/vendor/vizeiux/\"></li-viz></div>\
         <li-player id=\"dl-player\" layout=\"full\" persist=\"dantalion-listen\" label=\"Archive player\" tracks=\"{}\"></li-player></main>",
        esc(&note),
        esc(&json)
    )
}
