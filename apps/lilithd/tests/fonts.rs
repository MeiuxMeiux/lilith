//! W1-32: font upload as the fonts panel sends it (multipart). woff2 is stored
//! write-once under <data>/fonts, its licence note in font_licences; TTF/OTF and non-fonts are 415;
//! a licence note is required; settings.edit + CSRF + step-up gate it.

mod fonts_form;
use crate::rig;

use fonts_form::{form, post, woff2};
use rig::{parse, rig};

#[tokio::test]
async fn woff2_is_stored_once_with_its_licence_and_others_refused() {
    let r = rig();
    let plain = r.owner();
    let e = r.editor(&plain);
    let ok = form(
        "Nocturne Sans",
        "SIL OFL 1.1, see the font's licence.",
        &woff2(),
    );
    let (code, body) = post(&r, &plain, true, ok.clone()).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );
    assert!(
        !r.dir.path().join("data/fonts").exists(),
        "no step-up: nothing written"
    );
    let o = r.step_up(&plain);
    assert_eq!(post(&r, &o, false, ok.clone()).await.0, 403, "CSRF");
    assert_eq!(
        post(&r, &e, true, ok.clone()).await.0,
        403,
        "editor lacks settings.edit"
    );
    let (code, body) = post(&r, &o, true, ok.clone()).await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    let file = v["file"].as_str().unwrap();
    assert!(
        file.starts_with("/fonts/nocturne-sans.") && file.ends_with(".woff2"),
        "{file}"
    );
    let dir = r.dir.path().join("data/fonts");
    let name = &file["/fonts/".len()..];
    assert_eq!(std::fs::read(dir.join(name)).unwrap(), woff2());
    let q = "SELECT licence, note FROM font_licences WHERE family = 'Nocturne Sans'";
    let (lic, note): (String, String) = r.booted.state.store.read(|c| c.one(q, [])).unwrap();
    assert!(
        lic == "OFL-1.1" && note.contains("SIL OFL 1.1"),
        "{lic} {note}"
    );
    assert_eq!(
        post(&r, &o, true, ok).await.0,
        200,
        "same bytes again: no-op"
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

    let mut ttf = vec![0u8, 1, 0, 0];
    ttf.extend([0u8; 60]);
    let cases = [
        (
            form("Nocturne Sans", "OFL", &ttf),
            415,
            "convert_unavailable",
        ),
        (
            form("Nocturne Sans", "OFL", b"GIF89a not a font"),
            415,
            "not_a_font",
        ),
        (
            form("Nocturne Sans", "   ", &woff2()),
            400,
            "licence_required",
        ),
        (form("../etc", "OFL", &woff2()), 400, "bad_family"),
        (b"--x\r\n".to_vec(), 400, "bad_form"),
    ];
    for (body, code, why) in cases {
        let (got, text) = post(&r, &o, true, body).await;
        assert_eq!((got, parse(&text)["error"].as_str()), (code, Some(why)));
    }
    let mut bad_len = woff2();
    bad_len[11] = 99;
    let (got, _) = post(&r, &o, true, form("Nocturne Sans", "OFL", &bad_len)).await;
    assert_eq!(got, 415, "woff2 header length must match the file");
}
