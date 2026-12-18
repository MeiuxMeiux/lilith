//! W8-06: the `/build` page body (split from build_page.rs at its line cap): edition cards,
//! Full's add-on switches (li-switch in a GET form) and the two-column receipt.

use lilith_pricing::offer::ADDON;
use lilith_pricing::{Offer, Receipt};

use crate::build_page::PAGE;

/// HTML-escape text and attribute values.
pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Cents as dollars: `$1,234` (or `$1,234.56`); negative amounts get a leading minus.
pub fn money(cents: i64) -> String {
    let (sign, c) = if cents < 0 {
        ("-", -cents)
    } else {
        ("", cents)
    };
    let digits = (c / 100).to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    match c % 100 {
        0 => format!("{sign}${out}"),
        r => format!("{sign}${out}.{r:02}"),
    }
}

fn cards(o: &Offer, current: &str) -> String {
    let mut s = String::from("<nav class=\"bp-editions\" aria-label=\"Editions\">");
    for e in &o.edition {
        let cur = if e.id == current {
            " aria-current=\"page\""
        } else {
            ""
        };
        let blurb = o.copy.edition.get(&e.id).map_or("", String::as_str);
        s += &format!(
            "<a class=\"bp-card\" href=\"{PAGE}?edition={}\"{cur}><strong>{}</strong>\
             <span class=\"bp-base\">from {} setup</span><span>{}</span></a>",
            esc(&e.id),
            esc(&e.name),
            money(e.base.cents),
            esc(blurb)
        );
    }
    s + "</nav>"
}

fn switches(o: &Offer, ed: &str, picks: &[String]) -> String {
    let mut s = format!(
        "<form class=\"bp-addons\" method=\"get\" action=\"{PAGE}\"><h2>Add-ons</h2>\
         <input type=\"hidden\" name=\"edition\" value=\"{}\">",
        esc(ed)
    );
    for m in o.module.iter().filter(|m| m.edition == ADDON) {
        let on = if picks.contains(&m.id) {
            " checked"
        } else {
            ""
        };
        let tag = if m.ready { "" } else { " (custom build)" };
        s += &format!(
            "<li-switch name=\"m\" value=\"{}\" label=\"{}{tag}\"{on}></li-switch>",
            esc(&m.id),
            esc(&m.name)
        );
    }
    s + "<button class=\"bp-go\" type=\"submit\">Update receipt</button></form>"
}

/// The page body for receipt `r` (edition `r.edition`, `picks` = switched-on add-ons).
pub(crate) fn body(o: &Offer, r: &Receipt, picks: &[String]) -> String {
    let takes = o
        .edition(&r.edition)
        .is_some_and(|e| e.includes.iter().any(|g| g == ADDON));
    let note = if o.meta.approved {
        String::new()
    } else {
        "<p class=\"bp-note\">Proposed prices, not approved and not public.</p>".into()
    };
    format!(
        "<main class=\"bp-main\"><h1>{}</h1><p class=\"bp-lead\">{}</p>{note}{}{}{}</main>",
        esc(&o.copy.public_name),
        esc(&o.copy.one_line),
        cards(o, &r.edition),
        if takes {
            switches(o, &r.edition, picks)
        } else {
            String::new()
        },
        crate::build_page_receipt::table(o, r)
    )
}
