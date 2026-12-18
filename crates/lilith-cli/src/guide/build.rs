//! Guide build: one source for the web guide and the in-app Help reader. Writes
//! `<out>/help.json` (the block model the app's Help reader loads), a static reader
//! (`index.html` + one page each, stylesheet linked, no inline script or style) and
//! copies the used pictures. Only inside `--out`; refuses when lint fails.

use super::parse::{self, Block, Page};
use std::fmt::Write as _;
use std::path::Path;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CSS: &str = ":root{color-scheme:light dark}body{font:16px/1.6 system-ui,sans-serif;max-width:46rem;margin:0 auto;padding:1rem}img{max-width:100%;height:auto}nav a{display:block}\n";

fn shell(title: &str, body: &str) -> String {
    format!("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><link rel=\"stylesheet\" href=\"help.css\"></head>\n<body><main>\n{body}</main></body></html>\n", esc(title))
}

pub fn render(p: &Page) -> String {
    let mut b = String::from("<p><a href=\"index.html\">Help</a></p>\n");
    for bl in &p.blocks {
        let _ = match bl {
            Block::Heading { level, text } => writeln!(b, "<h{level}>{}</h{level}>", esc(text)),
            Block::Picture { alt, src } => writeln!(
                b,
                "<figure><img src=\"{}\" alt=\"{}\" loading=\"lazy\"></figure>",
                esc(src),
                esc(alt)
            ),
            Block::List { items } => writeln!(
                b,
                "<ul>{}</ul>",
                items
                    .iter()
                    .map(|i| format!("<li>{}</li>", esc(i)))
                    .collect::<String>()
            ),
            Block::Para { text } => writeln!(b, "<p>{}</p>", esc(text)),
        };
    }
    shell(&p.title, &b)
}

pub fn build(guide: &Path, out: &Path) -> std::io::Result<Vec<String>> {
    let pages: Vec<Page> = super::lint::pages(guide)
        .iter()
        .map(|(s, _, t)| parse::page(s, t))
        .collect();
    std::fs::create_dir_all(out.join("shots"))?;
    let mut wrote = Vec::new();
    let mut put = |name: &str, body: &[u8]| -> std::io::Result<()> {
        std::fs::write(out.join(name), body)?;
        wrote.push(name.to_string());
        Ok(())
    };
    let json = serde_json::to_string_pretty(
        &serde_json::json!({"schema": "lilith.help@1", "pages": pages}),
    )
    .unwrap_or_default();
    put("help.json", json.as_bytes())?;
    put("help.css", CSS.as_bytes())?;
    let toc: String = pages
        .iter()
        .map(|p| format!("<a href=\"{}.html\">{}</a>\n", esc(&p.slug), esc(&p.title)))
        .collect();
    put(
        "index.html",
        shell("Help", &format!("<h1>Help</h1>\n<nav>\n{toc}</nav>\n")).as_bytes(),
    )?;
    for p in &pages {
        put(&format!("{}.html", p.slug), render(p).as_bytes())?;
    }
    for n in super::lint::shots(guide) {
        std::fs::copy(guide.join("shots").join(&n), out.join("shots").join(&n))?;
        wrote.push(format!("shots/{n}"));
    }
    Ok(wrote)
}
