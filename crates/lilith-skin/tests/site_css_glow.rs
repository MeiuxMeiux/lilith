//! UI review 2026-12-15 #2: the public body texture (a gradient) must not tile in bands
//! with a hard seam when the body is shorter than the viewport: the body fills the
//! viewport and the texture paints once, fixed to it.
use lilith_skin::render::BASE_CSS;

fn body_rule() -> &'static str {
    let at = BASE_CSS.find("\nbody {").expect("body rule");
    let rest = &BASE_CSS[at..];
    &rest[..rest.find('}').unwrap()]
}

#[test]
fn body_texture_paints_once_over_the_whole_viewport() {
    let b = body_rule();
    assert!(b.contains("background-image: var(--li-texture"), "{b}");
    for want in [
        "min-height: 100dvh",
        "background-repeat: no-repeat",
        "background-attachment: fixed",
    ] {
        assert!(b.contains(want), "missing {want}: {b}");
    }
}
