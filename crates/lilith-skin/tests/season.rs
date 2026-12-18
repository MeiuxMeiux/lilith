//! Season layer: windows, validation, AA against a shipped skin, the CSS golden.
mod common;
use lilith_skin::season::{active, check_aa, season_css, skin_variants, validate, Overrides};
use lilith_skin::{MonthDay, Season, SeasonError};

fn md(m: u8, d: u8) -> MonthDay {
    MonthDay::new(m, d)
}

fn ov(pairs: &[(&str, &str)]) -> Overrides {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn season(id: &str, start: MonthDay, end: MonthDay) -> Season {
    Season {
        id: id.into(),
        name: "Winter".into(),
        start,
        end,
        dark: ov(&[("accent", "#7AB8FF"), ("scrim", "#0a0f1a")]),
        light: ov(&[("accent", "#1d4f91"), ("scrim", "#f7fbff")]),
        banner: Some("Warm wishes from Nocturne".into()),
    }
}

fn nocturne() -> (lilith_skin::season::Tokens, lilith_skin::season::Tokens) {
    let css = std::fs::read_to_string(common::repo().join("skins/nocturne/tokens.css")).unwrap();
    skin_variants(&css)
}

#[test]
fn window_edges_are_inclusive() {
    let s = [season("spring", md(3, 1), md(3, 31))];
    assert!(active(&s, md(2, 29)).is_none());
    assert_eq!(active(&s, md(3, 1)).unwrap().id, "spring");
    assert_eq!(active(&s, md(3, 31)).unwrap().id, "spring");
    assert!(active(&s, md(4, 1)).is_none());
}

#[test]
fn window_wraps_the_year() {
    let s = [season("winter", md(12, 20), md(1, 5))];
    for d in [md(12, 20), md(12, 31), md(1, 1), md(1, 5)] {
        assert_eq!(active(&s, d).unwrap().id, "winter", "{d:?}");
    }
    for d in [md(12, 19), md(1, 6), md(7, 1)] {
        assert!(active(&s, d).is_none(), "{d:?}");
    }
}

#[test]
fn overlap_is_refused_and_touching_is_fine() {
    let a = season("winter", md(12, 20), md(1, 5));
    let ok = [a.clone(), season("new-year", md(1, 6), md(1, 31))];
    validate(&ok).unwrap();
    let bad = [a, season("frost", md(1, 5), md(2, 1))];
    let e = validate(&bad).unwrap_err();
    assert!(
        matches!(&e, SeasonError::Overlap { a, b, month: 1, day: 5 } if a == "winter" && b == "frost"),
        "{e:?}"
    );
}

#[test]
fn cap_is_twelve() {
    let mut v: Vec<Season> = (1..=12u8)
        .map(|m| season(&format!("m{m}"), md(m, 1), md(m, 28)))
        .collect();
    validate(&v).unwrap();
    v.push(season("extra", md(12, 29), md(12, 30)));
    assert_eq!(validate(&v).unwrap_err(), SeasonError::TooMany(13));
}

#[test]
fn bad_shapes_are_typed_errors() {
    let base = season("winter", md(12, 20), md(1, 5));
    let mut s = base.clone();
    s.dark.insert("accent".into(), "#12345".into());
    assert!(matches!(validate(&[s]), Err(SeasonError::BadHex { token, .. }) if token == "accent"));
    let mut s = base.clone();
    s.dark.insert("bg".into(), "#000000".into());
    s.light.insert("bg".into(), "#ffffff".into());
    assert!(
        matches!(validate(&[s]), Err(SeasonError::UnknownToken { token, .. }) if token == "bg")
    );
    let mut s = base.clone();
    s.light.remove("scrim");
    assert!(matches!(
        validate(&[s]),
        Err(SeasonError::VariantMismatch(_))
    ));
    let mut s = base.clone();
    s.id = "Winter Sale".into();
    assert!(matches!(validate(&[s]), Err(SeasonError::BadId(_))));
    let mut s = base.clone();
    s.end = md(2, 30);
    assert!(matches!(validate(&[s]), Err(SeasonError::BadDate(_))));
    let mut s = base.clone();
    s.banner = Some("x".repeat(81));
    assert!(matches!(validate(&[s]), Err(SeasonError::BannerTooLong(_))));
    let dup = [
        base.clone(),
        Season {
            start: md(6, 1),
            end: md(6, 2),
            ..base
        },
    ];
    assert!(matches!(validate(&dup), Err(SeasonError::DupId(_))));
}

#[test]
fn aa_passes_and_failure_names_the_pair() {
    let (dark, light) = nocturne();
    let s = season("winter", md(12, 20), md(1, 5));
    check_aa(&s, &dark, &light).unwrap();
    let mut bad = s.clone();
    bad.dark.insert("accent".into(), "#202020".into());
    let e = check_aa(&bad, &dark, &light).unwrap_err();
    assert!(
        matches!(&e, SeasonError::Contrast { variant: "dark", fg, bg, .. } if fg == "on-accent" && bg == "accent"),
        "{e:?}"
    );
    assert!(e.to_string().contains("on-accent on accent"), "{e}");
    let mut bad = s;
    bad.light.insert("scrim".into(), "#2a1532".into());
    let e = check_aa(&bad, &dark, &light).unwrap_err();
    assert!(
        matches!(&e, SeasonError::Contrast { variant: "light", fg, bg, .. } if fg == "text" && bg == "scrim")
    );
}

#[test]
fn css_golden() {
    let s = season("winter", md(12, 20), md(1, 5));
    let want = "[data-season=\"winter\"]{--li-accent:#7ab8ff;--li-scrim:#0a0f1a;}\n\
[data-season=\"winter\"][data-theme=\"light\"]{--li-accent:#1d4f91;--li-scrim:#f7fbff;}\n\
@media (prefers-color-scheme: light){[data-season=\"winter\"][data-theme=\"auto\"]{--li-accent:#1d4f91;--li-scrim:#f7fbff;}\n}\n";
    assert_eq!(season_css(&s), want);
    let none = Season {
        dark: ov(&[]),
        light: ov(&[]),
        ..s
    };
    assert_eq!(season_css(&none), "");
}
