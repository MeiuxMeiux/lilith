//! W8-06 / REL-03: the /build receipt from the fictional Nocturne book (fixtures/nocturne/offer).
//! Golden numbers are worked by hand from that book; the "other stack" column stays hidden until
//! the book and every build row on the receipt are approved; ready=false bills the build row;
//! a half-approved book publishes only its approved rows (review-2 P1).
use lilith_pricing::{codes, receipt, Offer};

const BOOK: &str = include_str!("../../../fixtures/nocturne/offer/price-book.toml");

fn book() -> Offer {
    Offer::from_toml(BOOK).expect("price book decodes")
}

fn approve_all(o: &mut Offer) {
    o.meta.approved = true;
    for e in &mut o.edition {
        e.base.status = "approved".into();
    }
    for m in &mut o.module {
        m.build.status = "approved".into();
    }
}

#[test]
fn golden_receipts_match_the_spec_table() {
    let o = book();
    // (edition, a la carte, specialist, package, preset off, custom build, total) in cents
    let want = [
        ("core", 170_000, 221_000, 35_000, 3_500, 0, 31_500),
        ("site", 330_000, 429_000, 60_000, 6_000, 0, 54_000),
        ("studio", 540_000, 702_000, 70_000, 7_000, 200_000, 263_000),
        ("full", 550_000, 715_000, 80_000, 8_000, 200_000, 272_000),
    ];
    for (ed, ala, spec, pkg, off, custom, total) in want {
        let r = receipt(&o, ed, &[]).unwrap();
        let got = (
            r.alacarte_cents,
            r.specialist_cents,
            r.package_cents,
            r.preset_off_cents,
            r.custom_cents,
            r.total_cents,
        );
        assert_eq!(got, (ala, spec, pkg, off, custom, total), "{ed}");
        assert_eq!(r.lines[0].id, "base", "{ed}: base line first");
    }
}

#[test]
fn other_stack_column_is_hidden_until_everything_is_approved() {
    let mut o = book();
    assert!(!o.meta.approved, "the committed book is unapproved");
    assert!(!receipt(&o, "core", &[]).unwrap().show_other);
    o.meta.approved = true; // book flag alone: build rows still proposed
    assert!(!receipt(&o, "core", &[]).unwrap().show_other);
    approve_all(&mut o);
    assert!(receipt(&o, "core", &[]).unwrap().show_other);
    o.module
        .iter_mut()
        .find(|m| m.id == "sign-in")
        .unwrap()
        .build
        .status = "proposed".into();
    assert!(!receipt(&o, "core", &[]).unwrap().show_other, "one row");
}

#[test]
fn not_ready_modules_bill_their_build_row_as_custom_build() {
    let o = book();
    let r = receipt(&o, "studio", &[]).unwrap();
    let custom: Vec<_> = r.lines.iter().filter(|l| l.custom).collect();
    assert_eq!(custom.len(), 1, "{custom:?}");
    for l in &custom {
        assert_eq!(l.lilith_cents, l.build_cents, "{}", l.id);
        assert!(!o.module.iter().find(|m| m.id == l.id).unwrap().ready);
    }
    // A not-ready add-on picked in Full: custom build, outside the preset discount.
    let picks = ["live-editor".to_string(), "credits".to_string()];
    let p = receipt(&o, "full", &picks).unwrap();
    assert_eq!(p.custom_cents, 200_000 + 120_000);
    assert_eq!(p.package_cents, 80_000 + 10_000);
    assert_eq!(p.preset_off_cents, 9_000);
    assert_eq!(p.total_cents, 90_000 - 9_000 + 320_000);
}

#[test]
fn bad_editions_picks_and_rows_are_typed_errors() {
    let o = book();
    let addon = ["credits".to_string()];
    assert_eq!(
        receipt(&o, "nope", &[]).unwrap_err().code,
        codes::UNKNOWN_SKU
    );
    assert_eq!(
        receipt(&o, "core", &addon).unwrap_err().code,
        codes::UNKNOWN_SKU
    );
    let boxed = ["sign-in".to_string()];
    assert_eq!(
        receipt(&o, "full", &boxed).unwrap_err().code,
        codes::UNKNOWN_SKU
    );
    let off = BOOK.replacen("cents = 100000", "cents = 100001", 1);
    assert_eq!(Offer::from_toml(&off).unwrap_err().code, codes::INVARIANT);
    let extra = BOOK.replacen("[meta]\n", "[meta]\nsurprise = 1\n", 1);
    assert_eq!(Offer::from_toml(&extra).unwrap_err().code, codes::DECODE);
}

#[test]
fn a_half_approved_book_publishes_only_its_approved_rows() {
    let mut o = book();
    o.meta.approved = true;
    o.edition[0].base.status = "approved".into(); // core
    for id in ["sign-in", "desktop-app"] {
        let m = o.module.iter_mut().find(|m| m.id == id).unwrap();
        m.lilith.status = "approved".into(); // desktop-app is not ready: bills build, still proposed
    }
    let p = o.published();
    let eds: Vec<_> = p.edition.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(eds, ["core"], "proposed bases stay off the page");
    let mods: Vec<_> = p.module.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        mods,
        ["sign-in"],
        "audit-log proposed, desktop-app bills a proposed build row"
    );
    let r = receipt(&p, "core", &[]).unwrap();
    assert_eq!(r.package_cents, 20_000 + 10_000);
    assert!(
        receipt(&p, "site", &[]).is_err(),
        "an unpublished edition is unknown"
    );
}
