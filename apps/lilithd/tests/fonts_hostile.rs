//! BETA-UP-02 (SECURITY-REVIEW-1 U6): hostile woff2 uploads are refused with a stable
//! reason code before anything is written; every vendored face still passes.

mod fonts_form;
use crate::rig;

use fonts_form::{br, form, head, mk, post, set, LORA};
use lilithd::fonts::check::{check, MAX_SFNT};
use rig::{parse, rig};

#[test]
fn every_vendored_face_passes_and_a_minimal_one_too() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/kit/fonts/files");
    let mut seen = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "woff2") {
            assert_eq!(check(&std::fs::read(&p).unwrap()), Ok(()), "{p:?}");
            seen += 1;
        }
    }
    assert!(seen >= 10, "{seen}");
    assert_eq!(check(&head(50, &br(&[7u8; 50]))), Ok(()));
}

#[tokio::test]
async fn hostile_fonts_are_refused_and_nothing_is_stored() {
    let r = rig();
    let o = r.step_up(&r.owner());
    let lora = LORA.to_vec();
    let mut magic = lora.clone();
    magic[..4].copy_from_slice(b"wOFF");
    let cut = lora[..20_000].to_vec();
    let mut tables0 = lora.clone();
    tables0[12..14].copy_from_slice(&[0, 0]);
    let mut tables_huge = lora.clone();
    tables_huge[12..14].copy_from_slice(&[0xFF, 0xFF]);
    let fifty = br(&[7u8; 50]);
    let over_end = 50 + fifty.len() as u32;
    let bomb = br(&vec![0u8; MAX_SFNT as usize + 4096]);
    let cases: Vec<(&str, Vec<u8>, u16, &str)> = vec![
        ("bad magic", magic, 415, "not_a_font"),
        (
            "truncated, header length kept",
            cut.clone(),
            415,
            "not_a_font",
        ),
        (
            "truncated, header length fixed",
            set(cut, 8, 20_000),
            415,
            "woff2_bounds",
        ),
        ("numTables 0", tables0, 415, "woff2_num_tables"),
        ("numTables 65535", tables_huge, 415, "woff2_num_tables"),
        (
            "ttcf flavor",
            set(lora.clone(), 4, 0x7474_6366),
            415,
            "woff2_header",
        ),
        (
            "dir entry past end",
            mk(1, &[0x3F, b'a', b'b'], &[]),
            415,
            "woff2_directory",
        ),
        (
            "more tables than entries",
            mk(3, &[0x01, 0x32], &[]),
            415,
            "woff2_directory",
        ),
        (
            "base128 leading zero",
            mk(1, &[0x01, 0x80, 0x32], &fifty),
            415,
            "woff2_directory",
        ),
        (
            "duplicate tag",
            mk(2, &[1, 25, 1, 25], &fifty),
            415,
            "woff2_directory",
        ),
        (
            "glyf without loca",
            mk(1, &[0x0A, 50, 50], &fifty),
            415,
            "woff2_directory",
        ),
        (
            "compressed size past end",
            set(head(50, &fifty), 20, over_end),
            415,
            "woff2_bounds",
        ),
        (
            "meta overlaps data",
            set(set(head(50, &fifty), 28, 48), 32, 4),
            415,
            "woff2_bounds",
        ),
        (
            "claims more than it holds",
            head(100, &fifty),
            415,
            "woff2_brotli",
        ),
        (
            "holds more than it claims",
            head(10, &fifty),
            413,
            "woff2_too_big",
        ),
        (
            "not brotli",
            head(50, b"\xff\xff\xff\xff\xff\xff"),
            415,
            "woff2_brotli",
        ),
        (
            "totalSfntSize over cap",
            set(head(50, &fifty), 16, u32::MAX),
            413,
            "woff2_too_big",
        ),
        (
            "directory over cap",
            head(MAX_SFNT as u32 + 1, &fifty),
            413,
            "woff2_too_big",
        ),
        (
            "brotli bomb at the cap",
            head(MAX_SFNT as u32, &bomb),
            413,
            "woff2_too_big",
        ),
    ];
    for (what, file, code, why) in cases {
        let (got, text) = post(&r, &o, true, form("Nocturne Sans", "OFL", &file)).await;
        let reason = parse(&text)["error"].as_str().map(str::to_owned);
        assert_eq!((got, reason.as_deref()), (code, Some(why)), "{what}");
    }
    assert!(!r.dir.path().join("data/fonts").exists(), "nothing stored");
}
