//! The header's main nav and its small-screen sheet. Wide screens see the plain link row;
//! below the tablet breakpoint (`nav.css`) the row folds into one Menu control that opens
//! the same list as a sheet. Without JS the control is a `#li-nav` fragment link and
//! `:target` opens the sheet; the `nav` island upgrades it (focus trap, Esc, scrim).

//! Mounted as `chrome::nav`; its styles ride in `BASE_CSS` right after `site.css`.

use crate::render::url::esc;
use crate::render::{extras, Page, Site};

fn local(href: &str) -> bool {
    href.starts_with('/') && !href.starts_with("//") && !href.contains(['"', '<', '>', '\\'])
}

/// `<li>` links for `nav`, same-origin only, `aria-current` on `current`.
pub(crate) fn links(nav: &[(String, String)], current: &str) -> String {
    nav.iter()
        .filter(|(href, label)| local(href) && !label.trim().is_empty())
        .map(|(href, label)| {
            let cur = if href == current {
                " aria-current=\"page\""
            } else {
                ""
            };
            format!("<li><a href=\"{}\"{cur}>{}</a></li>", esc(href), esc(label))
        })
        .collect()
}

/// `<header>`: the site name linking home, then the main nav (omitted when empty) with
/// its Menu control and sheet wrapper.
pub(crate) fn header(site: &Site, page: &Page) -> String {
    let items = links(&page.nav, &page.path);
    let (name, class) = extras::name(site, page);
    let nav = if items.is_empty() {
        String::new()
    } else {
        format!(
            "<nav class=\"li-site-nav\" id=\"li-nav\" aria-label=\"Main\" data-island=\"nav\">\
<a class=\"li-nav-open\" href=\"#li-nav\" aria-controls=\"li-nav-sheet\" aria-expanded=\"false\">Menu</a>\
<div class=\"li-nav-sheet\" id=\"li-nav-sheet\"><a class=\"li-nav-close\" href=\"#\">Close</a>\
<ul>{items}</ul></div></nav>"
        )
    };
    format!(
        "<header class=\"li-site-header\"><a class=\"li-site-name{class}\" href=\"/\">{}</a>{nav}</header>",
        esc(name)
    )
}
