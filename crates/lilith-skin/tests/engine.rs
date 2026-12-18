mod common;
use common::*;
use lilith_skin::SkinError;
use std::collections::BTreeMap;

#[test]
fn renders_with_tokens_and_escapes() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[]);
    let d = skin(
        t.path(),
        "velvet",
        &[("page.html", "{{ tokens.bg }}|{{ x }}|{{ skin.name }}")],
    );
    assert!(e.activate_dir(&d).is_none());
    let out = e
        .render("page.html", BTreeMap::from([("x", "<b>")]))
        .unwrap();
    assert!(out.ends_with("|&lt;b&gt;|Velvet"), "{out}");
    assert!(out.starts_with('#'));
}

#[test]
fn product_beats_skin_beats_default() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", "product")]);
    assert_eq!(e.render("page.html", ()).unwrap(), "product");
    let e2 = engine(t.path(), &[]);
    let d = skin(
        t.path(),
        "paper",
        &[("page.html", "skin"), ("extra.html", "x")],
    );
    e2.activate_dir(&d);
    assert_eq!(e2.render("page.html", ()).unwrap(), "skin");
    assert_eq!(e2.render("base.html", ()).unwrap(), "base"); // inherited from default
}

#[test]
fn switch_and_revert() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[]);
    assert_eq!(e.active_id(), "nocturne");
    assert!(!e.revert());
    let d = skin(t.path(), "paper", &[("page.html", "paper")]);
    assert!(e.activate_dir(&d).is_none());
    assert_eq!(e.render("page.html", ()).unwrap(), "paper");
    assert!(e.revert());
    assert_eq!(e.render("page.html", ()).unwrap(), "default:nocturne");
    assert!(e.revert()); // reverting again goes forward
    assert_eq!(e.active_id(), "paper");
}

#[test]
fn broken_skin_falls_back_with_reason() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[]);
    let d = skin(t.path(), "paper", &[("page.html", "{% if %}")]);
    let fb = e.activate_dir(&d).expect("fallback");
    assert!(matches!(fb.reason, SkinError::Template { .. }), "{fb:?}");
    assert_eq!(fb.skin, "paper");
    assert_eq!(e.active_id(), "nocturne");
    assert_eq!(e.render("page.html", ()).unwrap(), "default:nocturne");
}

#[test]
fn templates_cannot_leave_the_pack() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("x"), "SECRET").unwrap();
    let e = engine(t.path(), &[]);
    for inc in [
        "../x",
        "/etc/passwd",
        "../../skins/nocturne/skin.toml",
        "templates/../../x",
        "file:///etc/passwd",
    ] {
        let src = format!("{{% include \"{inc}\" %}}");
        let d = skin(t.path(), "paper", &[("page.html", &src)]);
        assert!(e.activate_dir(&d).is_none());
        let r = e.render("page.html", ());
        assert!(matches!(r, Err(SkinError::Template { .. })), "{inc}: {r:?}");
    }
}

#[test]
fn runaway_templates_are_stopped() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[]);
    let spin = "{% for i in range(90000) %}{% for j in range(90000) %}x{% endfor %}{% endfor %}";
    let rec = "{% macro f(n) %}{{ f(n + 1) }}{% endmacro %}{{ f(0) }}";
    let inc = "{% include \"page.html\" %}";
    let d = skin(
        t.path(),
        "paper",
        &[("spin.html", spin), ("rec.html", rec), ("page.html", inc)],
    );
    assert!(e.activate_dir(&d).is_none());
    for n in ["spin.html", "rec.html", "page.html"] {
        assert!(e.render(n, ()).is_err(), "{n} must error, not run away");
    }
}
