//! W7-05h footer "Report a problem" link: off by default, `from=` is the page's own path
//! percent-encoded (then escaped), omitted on the report page, cached per flag.
mod common;
use common::*;
use lilith_skin::render::report::{render_report_page, BotFields, ReportForm, REPORT_KINDS};
use lilith_skin::render::{Page, Renderer, Site, SkinHtml, PAGE_TEMPLATE, REPORT_LABEL};

fn page(path: &str, on: bool) -> Page {
    Page {
        path: path.into(),
        title: "T".into(),
        report_link: on,
        ..Page::default()
    }
}

fn with<T>(f: impl FnOnce(&Renderer<&lilith_skin::Engine>) -> T) -> T {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    f(&Renderer::new(&e, site, 8))
}

fn footer(h: &str) -> &str {
    let at = h.find("<footer").expect("footer");
    &h[at..h[at..].find("</footer>").unwrap() + at]
}

fn link(path: &str) -> String {
    with(|r| footer(&r.render(&page(path, true)).unwrap()).to_string())
}

#[test]
fn present_when_on_absent_by_default() {
    let off = with(|r| r.render(&page("/", false)).unwrap().to_string());
    assert!(!off.contains("li-report-link"), "{off}");
    let on = link("/");
    let want =
        format!("<a class=\"li-report-link\" href=\"/p/tickets/new?from=%2F\">{REPORT_LABEL}</a>");
    assert!(on.contains(&want), "{on}");
}

#[test]
fn from_is_percent_encoded() {
    let h = link("/a b/c?x=1&y=2#frag");
    assert!(
        h.contains("?from=%2Fa%20b%2Fc%3Fx%3D1%26y%3D2%23frag\""),
        "{h}"
    );
    let h = link("/café/夜");
    assert!(h.contains("?from=%2Fcaf%C3%A9%2F%E5%A4%9C\""), "{h}");
}

#[test]
fn hostile_path_is_inert() {
    let h = link("/x\"><script>alert(1)</script>'");
    assert!(!h.contains("<script") && !h.contains("\"&gt;"), "{h}");
    let href = h.split("li-report-link\" href=\"").nth(1).unwrap();
    let href = &href[..href.find('"').unwrap()];
    assert!(href
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/?=%-._~".contains(&b)));
}

#[test]
fn report_page_omits_it() {
    assert!(!link("/p/tickets/new").contains("li-report-link"));
    let body = with(|r| {
        r.render_html(&page("/p/tickets/new", true), None, &empty())
            .unwrap()
    });
    assert!(!body.contains("li-report-link"), "{body}");
}

#[test]
fn cache_keys_the_flag_and_each_path_keeps_its_own_from() {
    with(|r| {
        let a = r.render(&page("/a", true)).unwrap();
        let b = r.render(&page("/b", true)).unwrap();
        assert!(a.contains("from=%2Fa\"") && b.contains("from=%2Fb\""));
        let off = r.render(&page("/a", false)).unwrap();
        assert!(!off.contains("li-report-link"), "flag must be in the key");
        assert!(r.render(&page("/a", true)).unwrap().contains("from=%2Fa\""));
    });
}

/// The report page body, as the tickets host renders it.
fn empty() -> SkinHtml {
    let f = ReportForm {
        fields: BotFields::default(),
        csrf: None,
        page_url: "/".into(),
        kinds: REPORT_KINDS,
        title: String::new(),
        body: String::new(),
    };
    render_report_page(&f, None)
}
