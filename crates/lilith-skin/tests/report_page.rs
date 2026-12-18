//! W7-05g: the no-JS report page body (note + refilled form) as `SkinHtml`, worn by
//! `Renderer::render_html` (full chrome, never cached, islands script external only).
mod common;
use common::engine;
use lilith_skin::render::report::REPORT_KINDS;
use lilith_skin::render::report::{render_report_page, BotFields, ReportForm, ReportNote};
use lilith_skin::render::{Page, Renderer, Site, PAGE_TEMPLATE};

fn form<'a>() -> ReportForm<'a> {
    ReportForm {
        fields: BotFields::default(),
        csrf: None,
        page_url: "/".into(),
        kinds: REPORT_KINDS,
        title: String::new(),
        body: String::new(),
    }
}

#[test]
fn page_body_notes_and_full_page() {
    let mut f = form();
    f.title = "Nocturne <b>".into();
    let sent = render_report_page(&f, Some(&ReportNote::Sent(7)));
    assert!(sent
        .as_str()
        .contains("role=\"status\">Report #7 received</p>"));
    let bad = ReportNote::Refused("Too <fast>".into());
    let bad = render_report_page(&f, Some(&bad));
    assert!(bad.as_str().contains("role=\"alert\">Too &lt;fast&gt;</p>"));
    assert!(bad.as_str().contains("value=\"Nocturne &lt;b&gt;\""));
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    let pg = Page {
        path: "/p/tickets/new".into(),
        title: "Report".into(),
        ..Page::default()
    };
    let h = r.render_html(&pg, None, &bad).unwrap();
    assert!(
        h.starts_with("<!doctype html>")
            && h.contains("<main id=\"main\" tabindex=\"-1\" data-island=\"motion-reveal\"><section class=\"li-report-page\">")
    );
    assert!(h.contains("<script type=\"module\" src=\"/assets/islands.h.js\"></script>"));
    assert!(!h.contains("style="));
    for s in h.split("<script").skip(1) {
        let ok = s.starts_with(" type=\"module\" src=")
            || s.starts_with(" type=\"application/ld+json\"");
        assert!(ok, "inline script: {s}");
    }
    assert_eq!(r.cached(), 0, "never cached");
}
