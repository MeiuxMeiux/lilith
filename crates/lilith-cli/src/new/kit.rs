//! Kits (DS-55): a named layer on `lilith new --profile site`: content files (pages, settings,
//! mail templates) embedded from templates/kits/<kit>/, filled with plain `{{key}}`
//! substitution; a kit file replaces a base file at its path. Plugins: `--plugins` flag, then
//! brief, then the kit preset. How to add a kit: docs/KITS.md.
use super::opts::Opts;
use super::render::{title, File};

/// One kit: id, summary, organ, plugin preset, `off` (registry ids shipped disabled), files.
pub struct Kit {
    pub id: &'static str,
    pub summary: &'static str,
    pub needs_organ: &'static str,
    pub plugins: &'static [&'static str],
    pub off: &'static [&'static str],
    pub files: &'static [(&'static str, &'static str)],
}

/// Every kit `lilith new --kit` knows.
pub const KITS: &[Kit] = &[Kit {
    id: "artist",
    summary: "band / artist site: mixes, gigs, gallery, press, links, booking, contact",
    needs_organ: "site",
    plugins: &[
        "content",
        "mail",
        "intake",
        "media",
        "tickets",
        "roadmap",
        "curtain",
        "events",
        "calendar",
        "changelog",
    ],
    off: &["coin"],
    files: super::kit_files::ARTIST,
}];

pub fn find(id: &str) -> Option<&'static Kit> {
    KITS.iter().find(|k| k.id == id)
}

/// Every kit as `id (summary)`, `; ` separated (the "known:" list of errors).
pub fn list() -> String {
    let row = |k: &Kit| format!("{} ({})", k.id, k.summary);
    KITS.iter().map(row).collect::<Vec<_>>().join("; ")
}

/// Check a kit name (flag or brief) against KITS; Err is a usage message.
pub fn pick(id: Option<String>) -> Result<Option<String>, String> {
    match id {
        Some(k) if find(&k).is_none() => Err(format!("unknown kit {k:?}; known: {}", list())),
        k => Ok(k),
    }
}

/// A kit needs its organ in the plan (the artist kit needs `site`).
pub fn fits(id: Option<&str>, organs: &[String]) -> Result<(), String> {
    match id.and_then(find) {
        Some(k) if !organs.iter().any(|o| o == k.needs_organ) => Err(format!(
            "kit {:?} needs the {} organ (--profile site)",
            k.id, k.needs_organ
        )),
        _ => Ok(()),
    }
}

/// The kit's plugin preset as owned ids (None without a kit).
pub fn preset(id: Option<&str>) -> Option<Vec<String>> {
    let k = find(id?)?;
    Some(k.plugins.iter().map(|p| p.to_string()).collect())
}

/// Add the files of `o.kit` (if any) to `files`, filled from the brief's `[artist]` table
/// (new/kit_brief.rs); a kit file replaces a base file at its path.
pub fn layer(o: &Opts, files: &mut Vec<File>) {
    let Some(kit) = o.kit.as_deref().and_then(find) else {
        return;
    };
    let a = o.artist.as_ref();
    let t = a
        .and_then(|a| a.title.clone())
        .unwrap_or_else(|| title(&o.name));
    let mut vars = super::kit_fill::vars(a);
    vars.extend([
        ("{{name}}", o.name.clone()),
        ("{{title}}", t),
        ("{{domain}}", o.domain.clone()),
    ]);
    for (path, t) in kit.files {
        let text = vars.iter().fold(t.to_string(), |s, (k, v)| s.replace(k, v));
        let text = match a {
            Some(a) => super::kit_fill::fill(path, &text, a),
            None => text,
        };
        let f = File {
            path,
            text,
            exec: path.ends_with(".sh"),
        };
        match files.iter_mut().find(|b| b.path == *path) {
            Some(b) => *b = f,
            None => files.push(f),
        }
    }
}

#[cfg(test)]
#[test]
fn artist_preset_is_registry_ids_and_coin_slot_is_off() {
    let k = &KITS[0];
    assert!(k
        .plugins
        .iter()
        .chain(k.off)
        .all(|p| super::plugins::known(p)));
    assert!(k.off == ["coin"] && !k.plugins.contains(&"coin"));
}
