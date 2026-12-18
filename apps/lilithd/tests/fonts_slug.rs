//! BETA-U8 (SECURITY-REVIEW-1 U8): families that slug alike (`a b`, `a-b`, `A B`) cannot
//! share a stored name. The second one is 409 `font_family_taken` naming the stored family,
//! with nothing written (no file, row, licence note or audit row), in either order and for
//! the same or different bytes. Re-uploading the same family is a no-op that echoes it.

mod fonts_form;
use crate::rig;

use fonts_form::{form, post, woff2, woff2_of};
use rig::{parse, rig, Rig, Who};

fn count(r: &Rig, sql: &str) -> i64 {
    let q = |c: &lilith_store::Conn<'_>| c.one::<(i64,)>(sql, []);
    r.booted.state.store.read(q).unwrap().0
}

/// (fonts rows, licence rows, font.upload audit rows, files on disk)
fn tally(r: &Rig) -> (i64, i64, i64, usize) {
    let dir = r.dir.path().join("data/fonts");
    let files = std::fs::read_dir(dir).map_or(0, |d| d.count());
    (
        count(r, "SELECT COUNT(*) FROM fonts"),
        count(r, "SELECT COUNT(*) FROM font_licences"),
        count(
            r,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'font.upload'",
        ),
        files,
    )
}

async fn up(r: &Rig, o: &Who, family: &str, note: &str, bytes: &[u8]) -> (u16, serde_json::Value) {
    let (code, body) = post(r, o, true, form(family, note, bytes)).await;
    (code, parse(&body))
}

async fn collides(first: &str, second: &str) {
    let r = rig();
    let o = r.step_up(&r.owner());
    let (code, v) = up(&r, &o, first, "first note", &woff2()).await;
    assert_eq!((code, v["family"].as_str()), (200, Some(first)), "{v}");
    let before = tally(&r);
    assert_eq!(before, (1, 1, 1, 1));
    for bytes in [woff2(), woff2_of(woff2().len() + 64)] {
        let (code, v) = up(&r, &o, second, "second note", &bytes).await;
        assert_eq!(code, 409, "{first:?} then {second:?}: {v}");
        assert_eq!(v["error"], "font_family_taken");
        assert_eq!(v["family"], first, "names the stored family");
        assert_eq!(tally(&r), before, "nothing written");
    }
    let q = "SELECT family || '|' || note FROM font_licences";
    let note: (String,) = r.booted.state.store.read(|c| c.one(q, [])).unwrap();
    assert_eq!(note.0, format!("{first}|first note"));
}

#[tokio::test]
async fn space_then_dash_is_refused() {
    collides("Nocturne Sans", "Nocturne-Sans").await;
}

#[tokio::test]
async fn dash_then_space_is_refused() {
    collides("Nocturne-Sans", "Nocturne Sans").await;
}

#[tokio::test]
async fn case_only_difference_is_refused() {
    collides("Nocturne Sans", "nocturne sans").await;
}

#[tokio::test]
async fn same_family_again_is_a_no_op_that_echoes_it() {
    let r = rig();
    let o = r.step_up(&r.owner());
    let (code, a) = up(&r, &o, "Nocturne Sans", "note", &woff2()).await;
    assert_eq!(code, 200, "{a}");
    let (code, b) = up(&r, &o, "Nocturne Sans", "note", &woff2()).await;
    assert_eq!(code, 200, "{b}");
    assert_eq!(a, b, "same reply");
    assert_eq!(tally(&r), (1, 1, 1, 1), "no-op");

    let (code, c) = up(&r, &o, "Nocturne Sans", "newer note", &woff2()).await;
    assert_eq!((code, c["family"].as_str()), (200, Some("Nocturne Sans")));
    assert_eq!(tally(&r), (1, 2, 1, 1), "only the newer note is added");

    let (code, d) = up(
        &r,
        &o,
        "Nocturne Sans",
        "newer note",
        &woff2_of(woff2().len() + 64),
    )
    .await;
    assert_eq!(code, 200, "a second face of the same family: {d}");
    assert_eq!(tally(&r), (2, 2, 2, 2));
}
