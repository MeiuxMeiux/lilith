//! Filling kit text from the artist brief (DS-56): plain vars every kit file gets, then the
//! `{{fill:<field>}}` markers the brief answers. Values land inside TOML strings, escaped.

use super::kit_brief::{provider, Artist, Mix, Quote};
/// A TOML basic-string body (no quotes) for `s`.
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn label(key: &str) -> String {
    match key {
        "soundcloud" => "SoundCloud".into(),
        "youtube" => "YouTube".into(),
        _ => super::render::title(key),
    }
}

/// Plain vars every kit file gets (defaults without a brief).
pub fn vars(a: Option<&Artist>) -> Vec<(&'static str, String)> {
    let a = a.cloned().unwrap_or_default();
    let mut ids = vec!["soundcloud"];
    for p in a.mixes.iter().filter_map(|m| provider(&m.url)) {
        if !ids.contains(&p) {
            ids.push(p);
        }
    }
    vec![
        ("{{booking}}", a.booking_mailbox.unwrap_or("booking".into())),
        ("{{coin_slug}}", a.coin_slug.unwrap_or_default()),
        (
            "{{embed_providers}}",
            ids.iter()
                .map(|i| format!("{i:?}"))
                .collect::<Vec<_>>()
                .join(", "),
        ),
    ]
}

/// Fill the markers of kit file `path` the brief answers; the rest stay markers.
pub fn fill(path: &str, text: &str, a: &Artist) -> String {
    let mix = |m: &Mix| {
        let len = m
            .length
            .as_ref()
            .map(|l| format!(", length = \"{}\"", esc(l)))
            .unwrap_or_default();
        let g: Vec<String> = m.genres.iter().map(|g| format!("\"{}\"", esc(g))).collect();
        format!(
            "  {{ title = \"{}\", url = \"{}\"{len}, genres = [{}] }},",
            esc(&m.title),
            esc(&m.url),
            g.join(", ")
        )
    };
    let social = |(k, v): (&String, &String)| match path.ends_with("pages/links.toml") {
        true => format!(
            "[[blocks.links]]\nlabel = \"{}\"\nhref = \"{}\"",
            esc(&label(k)),
            esc(v)
        ),
        false => format!("{k} = \"{}\"", esc(v)),
    };
    let quote = |q: &Quote| format!("\u{201c}{}\u{201d} ({})", q.quote, q.source);
    let mut out = Vec::new();
    for line in text.split_inclusive('\n') {
        let nl = if line.ends_with('\n') { "\n" } else { "" };
        if line.contains("{{fill:mixes}}") && !a.mixes.is_empty() {
            let rows: Vec<String> = a.mixes.iter().map(mix).collect();
            out.push(format!("mixes = [\n{}\n]{nl}", rows.join("\n")));
        } else if line.contains("{{fill:socials}}") && !a.socials.is_empty() {
            out.push(a.socials.iter().map(social).collect::<Vec<_>>().join("\n") + nl);
        } else {
            out.push(line.to_string());
        }
    }
    let bio = a.bio.join("\n\n");
    let press: Vec<String> = a.press.iter().map(quote).collect();
    let strings = [
        ("tagline", a.tagline.clone().unwrap_or_default()),
        ("bio", bio),
        ("press", press.join("\n\n")),
    ];
    strings
        .iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .fold(out.concat(), |t, (k, v)| {
            t.replace(&format!("{{{{fill:{k}}}}}"), &esc(v))
        })
}
