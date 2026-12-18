//! M8-03a: golden snapshots (template x dark/light HTML, one text twin per template),
//! deterministic output, schema refusals, escaping of hostile values.

use std::collections::BTreeMap;
use std::path::Path;

use crate::common;

use common::mailer;
use mail::templates::{TemplateError, Theme, RECEIPT, WELCOME};

/// Compare with tests/golden/<name>; `MAIL_BLESS=1` rewrites the file instead.
fn golden(name: &str, got: &str) {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("MAIL_BLESS").is_some() {
        std::fs::write(&p, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&p)
        .unwrap_or_else(|_| panic!("missing golden {name}; run with MAIL_BLESS=1"));
    assert_eq!(
        got, want,
        "golden {name} differs; rerun with MAIL_BLESS=1 if intended"
    );
}

fn vars(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn golden_matrix_template_by_theme() {
    let m = mailer();
    let ids: Vec<String> = m.ids().map(String::from).collect();
    assert_eq!(ids, vec![RECEIPT.to_string(), WELCOME.to_string()]);
    for id in &ids {
        let dark = m.preview(id, Theme::Dark).unwrap();
        let light = m.preview(id, Theme::Light).unwrap();
        golden(&format!("{id}.dark.html"), &dark.html);
        golden(&format!("{id}.light.html"), &light.html);
        assert_eq!(dark.text, light.text, "text twin is theme-independent");
        assert_eq!(dark.subject, light.subject);
        golden(
            &format!("{id}.txt"),
            &format!("Subject: {}\n\n{}", dark.subject, dark.text),
        );
        assert_ne!(dark.html, light.html, "themes paint different colors");
        assert_eq!(m.preview(id, Theme::Dark).unwrap(), dark, "deterministic");
    }
}

#[test]
fn colors_are_explicit_hex_from_skin_tokens() {
    let m = mailer();
    let dark = m.preview(WELCOME, Theme::Dark).unwrap().html;
    let light = m.preview(WELCOME, Theme::Light).unwrap().html;
    assert!(
        dark.contains("background-color:#1a1020;"),
        "nocturne dark bg"
    );
    assert!(
        light.contains("background-color:#fbf6fa;"),
        "nocturne light bg"
    );
    assert!(!dark.contains("var(--") && !dark.contains("<link") && !dark.contains("<style"));
    assert!(dark.contains("max-width:600px") && dark.contains("color-scheme"));
}

#[test]
fn text_twin_is_readable() {
    let r = mailer().preview(WELCOME, Theme::Dark).unwrap();
    assert!(r.text.starts_with("# Welcome, Rowan\n\n"), "{}", r.text);
    assert!(r
        .text
        .contains("Confirm email: https://nocturne.example/confirm/sample"));
    assert!(
        !r.text.contains('<') && !r.text.contains("&#"),
        "{}",
        r.text
    );
    assert_eq!(r.subject, "Welcome to Nocturne, Rowan");
}

#[test]
fn schema_refusals_are_typed() {
    let m = mailer();
    let miss = m.render(WELCOME, &vars(&[("name", "Rowan")]), Theme::Dark);
    assert!(
        matches!(miss, Err(TemplateError::MissingVar { ref name, .. }) if name == "confirm_url")
    );
    let blank = vars(&[("name", "  "), ("confirm_url", "https://n.example/c")]);
    assert!(matches!(
        m.render(WELCOME, &blank, Theme::Dark),
        Err(TemplateError::MissingVar { .. })
    ));
    let extra = vars(&[
        ("name", "R"),
        ("confirm_url", "https://n.example/c"),
        ("nmae", "x"),
    ]);
    assert!(matches!(
        m.render(WELCOME, &extra, Theme::Dark),
        Err(TemplateError::UnknownVar { .. })
    ));
    let js = vars(&[("name", "R"), ("confirm_url", "javascript:alert(1)")]);
    assert!(matches!(
        m.render(WELCOME, &js, Theme::Dark),
        Err(TemplateError::BadHref { .. })
    ));
    let long = vars(&[
        ("name", &"x".repeat(5000)),
        ("confirm_url", "https://n.example/c"),
    ]);
    assert!(matches!(
        m.render(WELCOME, &long, Theme::Dark),
        Err(TemplateError::ValueTooLong { .. })
    ));
    assert!(matches!(
        m.preview("nope", Theme::Dark),
        Err(TemplateError::UnknownTemplate(_))
    ));
}
