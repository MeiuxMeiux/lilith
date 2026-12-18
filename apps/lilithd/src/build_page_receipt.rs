//! W8-06: the `/build` receipt table (split from build_page_body.rs at its line cap):
//! item | other stack (only when approved) | Lilith, then subtotal, discount and total.

use lilith_pricing::{Offer, Receipt};

use crate::build_page_body::{esc, money};

fn row(name: &str, other: Option<String>, lilith: &str, show: bool, cls: &str) -> String {
    let mid = if show {
        format!("<td>{}</td>", other.unwrap_or_default())
    } else {
        String::new()
    };
    format!("<tr class=\"{cls}\"><th scope=\"row\">{name}</th>{mid}<td>{lilith}</td></tr>")
}

pub(crate) fn table(o: &Offer, r: &Receipt) -> String {
    let show = r.show_other;
    let other_head = if show {
        "<th scope=\"col\">Other stack</th>"
    } else {
        ""
    };
    let mut s = format!(
        "<table class=\"bp-receipt\"><caption>Your receipt</caption><thead><tr>\
         <th scope=\"col\">Item</th>{other_head}<th scope=\"col\">Lilith</th></tr></thead><tbody>"
    );
    for l in &r.lines {
        let mut name = esc(&l.name);
        if l.custom {
            name += &format!(
                " <span class=\"bp-chip\">{}</span>",
                esc(&o.copy.custom_label)
            );
        }
        let lil = money(l.lilith_cents);
        s += &row(&name, Some(money(l.build_cents)), &lil, show, "");
    }
    s += "</tbody><tfoot>";
    let spec = Some(money(r.specialist_cents));
    let sub = money(r.package_cents);
    s += &row(
        "Subtotal (package)",
        Some(money(r.alacarte_cents)),
        &sub,
        show,
        "",
    );
    let off = money(-r.preset_off_cents);
    s += &row("Edition discount", None, &off, show, "");
    if show {
        s += &row("Rust / Tauri 2 specialist rate", spec, "", show, "bp-spec");
    }
    s += &row("Custom build", None, &money(r.custom_cents), show, "");
    s += &row("Total", None, &money(r.total_cents), show, "bp-total");
    s + "</tfoot></table>"
}
