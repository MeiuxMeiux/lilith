//! Feedback kit: a report posted with a pinned spot stores its anchor; a bad pin is
//! refused before anything is filed; a report without one stays unpinned.
mod web_kit;

use web_kit::*;

fn pinned(x: &str) -> Vec<(String, Vec<u8>)> {
    let f = with(form("bug"), "x_pct", x.as_bytes());
    let f = with(f, "y_pct", b"40");
    let f = with(f, "selector", b"main .hero");
    with(f, "viewport", b"1440x900")
}

#[tokio::test]
async fn a_pinned_report_keeps_its_spot() {
    let k = kit("web-pin", Fake::bot_ok());
    let (code, _) = k.post(&pinned("25"), false).await;
    assert_eq!(code, 201);
    let t = &k.web.book().list(true).unwrap()[0];
    let a = k.web.book().anchor(&t.id).unwrap().unwrap();
    assert_eq!(
        (a.x_pct, a.y_pct, a.selector.as_str()),
        (25.0, 40.0, "main .hero")
    );
    let (code, _) = k.post(&form("idea"), false).await;
    assert_eq!(code, 201);
    let t = &k.web.book().list(true).unwrap()[0];
    assert_eq!(k.web.book().anchor(&t.id).unwrap(), None);
}

#[tokio::test]
async fn a_bad_pin_files_nothing() {
    let k = kit("web-pin-bad", Fake::bot_ok());
    let (code, b) = k.post(&pinned("140"), false).await;
    assert_eq!((code, b["error"].as_str()), (422, Some("bad_anchor")));
    assert!(k.web.book().list(true).unwrap().is_empty());
}
