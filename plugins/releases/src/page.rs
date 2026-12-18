//! The public pages as full documents: the downloads page (code form, or the unlocked
//! artifact list) and the "installing an unsigned app" help page. Every value from the
//! store is escaped here; `li-input`/`li-button` only, no inline script or style.

use axum::http::HeaderMap;

use crate::model::Release;

/// Mount point of the plugin (links are absolute).
pub const BASE: &str = "/p/releases";
/// Host-set request header: the hidden guard fields, `name=value&...` (as in mail).
pub const GUARD_HEADER: &str = "x-lilith-guard";
/// Host-set request header: the honeypot field name.
pub const TRAP_HEADER: &str = "x-lilith-guard-trap";

/// HTML-escape text and attribute values.
pub fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            '\'' => "&#39;".into(),
            c => c.to_string(),
        })
        .collect()
}

fn doc(title: &str, main: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title></head><body><main>{main}</main></body></html>",
        esc(title)
    )
}

/// Human size: B, KB, MB, GB with one decimal above bytes.
pub fn size(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1024.0 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", units[u])
    }
}

fn pairs(s: &str) -> impl Iterator<Item = (&str, &str)> {
    s.split('&').filter_map(|p| p.split_once('='))
}

fn summary(r: Option<&Release>) -> String {
    match r {
        None => "<p>No beta build is published yet.</p>".into(),
        Some(r) if r.notes.is_empty() => format!("<p>Current beta: {}</p>", esc(&r.version)),
        Some(r) => format!(
            "<p>Current beta: {}</p><p>{}</p>",
            esc(&r.version),
            esc(&r.notes)
        ),
    }
}

/// The code form; `refused` adds a neutral line after a bad code.
pub fn locked(r: Option<&Release>, h: &HeaderMap, refused: bool) -> String {
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or("");
    let mut hidden = String::new();
    for (k, v) in pairs(get(GUARD_HEADER)) {
        hidden += &format!(
            "<input type=\"hidden\" name=\"{}\" value=\"{}\">",
            esc(k),
            esc(v)
        );
    }
    let trap = get(TRAP_HEADER);
    if !trap.is_empty() {
        hidden += &format!(
            "<input type=\"text\" name=\"{}\" value=\"\" hidden tabindex=\"-1\" \
             autocomplete=\"off\" aria-hidden=\"true\">",
            esc(trap)
        );
    }
    let note = if refused {
        "<p role=\"status\">That code did not unlock downloads.</p>"
    } else {
        ""
    };
    let main = format!(
        "<h1>Beta downloads</h1>{}{note}\
         <form method=\"post\" action=\"{BASE}/unlock\">{hidden}\
         <li-input name=\"code\" label=\"Beta code\" autocomplete=\"off\" required></li-input>\
         <li-button type=\"submit\">Unlock downloads</li-button></form>\
         <p><a href=\"{BASE}/install\">Installing an unsigned app</a></p>",
        summary(r)
    );
    doc("Beta downloads", &main)
}

/// The unlocked list: one link per artifact through the grant, with size and sha256.
pub fn unlocked(r: Option<&Release>, grant: &str) -> String {
    let rows: String = r
        .map(|r| &r.artifacts[..])
        .unwrap_or_default()
        .iter()
        .map(|a| {
            format!(
                "<li><a href=\"{BASE}/dl/{}/{}\" download=\"{}\">{} {} ({})</a> \
                 <span>{}</span> <code>sha256 {}</code></li>",
                esc(grant),
                esc(&a.sha256),
                esc(&a.file_name),
                esc(&a.os),
                esc(&a.arch),
                esc(&a.file_name),
                size(a.size),
                esc(&a.sha256)
            )
        })
        .collect();
    let list = if rows.is_empty() {
        String::new()
    } else {
        format!("<ul>{rows}</ul>")
    };
    let main = format!(
        "<h1>Beta downloads</h1>{}{list}<p>These links work for one hour.</p>\
         <p><a href=\"{BASE}/install\">Installing an unsigned app</a></p>",
        summary(r)
    );
    doc("Beta downloads", &main)
}

/// The help page for unsigned beta installers (static text).
pub fn install() -> String {
    doc("Installing an unsigned app", include_str!("install.html"))
}
