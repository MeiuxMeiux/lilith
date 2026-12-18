//! W7-05e: no-JS report form. Field names must equal what the island POSTs.
use lilith_skin::render::report::{render_report_form, BotFields, ReportForm, REPORT_KINDS};

/// Mirrors ui/site-islands/report-form.js submit: fd.append('title'|'body'|'kind'|
/// 'page_url'), the bot fields from GET /p/tickets/new (`_t`, `_n`, `_pc`?, `website`)
/// and repeated `shot`. Keep in sync with that file.
const ISLAND_FIELDS: &[&str] = &[
    "title", "body", "kind", "page_url", "shot", "_t", "_n", "_pc", "website",
];

fn form<'a>(csrf: Option<&str>, page_url: &str) -> ReportForm<'a> {
    ReportForm {
        fields: BotFields {
            t: "171".into(),
            n: "abc".into(),
            pc: Some("9".into()),
        },
        csrf: csrf.map(Into::into),
        page_url: page_url.into(),
        kinds: REPORT_KINDS,
        title: String::new(),
        body: String::new(),
    }
}

fn html(f: &ReportForm) -> String {
    render_report_form(f).as_str().to_owned()
}

fn names(h: &str) -> Vec<String> {
    let mut v: Vec<String> = h
        .split("name=\"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_string())
        .collect();
    v.sort();
    v.dedup();
    v
}

#[test]
fn field_names_equal_the_island() {
    let h = html(&form(None, "/docs/a"));
    let mut want: Vec<String> = ISLAND_FIELDS.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(names(&h), want);
    assert!(h.contains("action=\"/p/tickets/new\""));
    assert!(h.contains("method=\"post\" enctype=\"multipart/form-data\""));
    assert!(h.contains("data-island=\"report\"") && h.contains("class=\"li-report\""));
    assert!(h.contains("maxlength=\"120\"") && h.contains("maxlength=\"8000\""));
    assert!(h.contains(
        "type=\"file\" name=\"shot\" accept=\"image/png,image/jpeg,image/webp\" multiple"
    ));
    for (v, _) in REPORT_KINDS {
        assert!(h.contains(&format!(
            "type=\"submit\" class=\"li-report-send\" name=\"kind\" value=\"{v}\""
        )));
    }
}

#[test]
fn csrf_present_and_absent() {
    let with = html(&form(Some("tok"), "/"));
    assert!(with.contains("<input type=\"hidden\" name=\"csrf\" value=\"tok\">"));
    let without = html(&form(None, "/"));
    assert!(!without.contains("name=\"csrf\""));
    let mut f = form(None, "/");
    f.fields.pc = None;
    assert!(!html(&f).contains("name=\"_pc\""));
}

#[test]
fn honeypot_is_hidden_by_class_and_attrs() {
    let h = html(&form(None, "/"));
    let i = h.find("name=\"website\"").unwrap();
    let start = h[..i].rfind("<label").unwrap();
    let end = i + h[i..].find("</label>").unwrap();
    let trap = &h[start..end];
    for a in [
        "class=\"li-report-trap\"",
        "aria-hidden=\"true\"",
        "tabindex=\"-1\"",
        "autocomplete=\"off\"",
        "value=\"\"",
    ] {
        assert!(trap.contains(a), "{a} missing in {trap}");
    }
}

#[test]
fn refused_page_url_is_omitted() {
    for bad in [
        "//evil.test/x",
        "https://evil.test/",
        "javascript:alert(1)",
        "docs/a",
        "/\\evil",
        "",
        " /a",
    ] {
        let h = html(&form(None, bad));
        assert!(!h.contains("name=\"page_url\""), "{bad:?} kept");
    }
    let ok = html(&form(None, "/docs/a?b=1"));
    assert!(ok.contains("name=\"page_url\" value=\"/docs/a?b=1\""));
}

#[test]
fn every_value_is_escaped() {
    let evil = "\"'<x>&";
    let kinds: &[(&str, &str)] = &[(evil, evil)];
    let f = ReportForm {
        fields: BotFields {
            t: evil.into(),
            n: evil.into(),
            pc: Some(evil.into()),
        },
        csrf: Some(evil.into()),
        page_url: format!("/p{evil}"),
        kinds,
        title: evil.into(),
        body: format!("{evil}</textarea><x>"),
    };
    let h = html(&f);
    assert!(!h.contains("<x>") && !h.contains("'<"));
    let esc = "&quot;&#x27;&lt;x&gt;&amp;";
    for n in ["_t", "_n", "_pc", "csrf"] {
        assert!(h.contains(&format!("name=\"{n}\" value=\"{esc}\"")), "{n}");
    }
    assert!(h.contains(&format!("value=\"{esc}\">{esc}</button>")));
    assert!(h.contains(&format!("name=\"page_url\" value=\"/p{esc}\"")));
    assert!(h.contains(&format!(
        "name=\"title\" value=\"{esc}\" required maxlength=\"120\""
    )));
    assert!(h.contains(&format!(
        "rows=\"5\">{esc}&lt;/textarea&gt;&lt;x&gt;</textarea>"
    )));
    assert_eq!(h.matches("</textarea>").count(), 1);
}

#[test]
fn no_inline_style_or_script() {
    let h = html(&form(Some("t"), "/a"));
    assert!(!h.contains("style=") && !h.contains("<script"));
    assert!(!h.contains("type=\"radio\"") && !h.contains("<select"));
}
