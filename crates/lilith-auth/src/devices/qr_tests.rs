//! QR self-checks: known vectors from the standard's worked examples, published byte
//! capacities, a full decode of every encoded symbol (format BCH, unmask, zigzag
//! read-back, Reed-Solomon check, byte-mode parse), and one golden symbol whose decode
//! was confirmed once with an independent reader (jsQR).

use super::decode::decode;
use super::tables::{self, blocks, ec_codewords, format_bits, version_bits};
use super::{Qr, TooLong};

#[test]
fn reed_solomon_matches_the_hello_world_1m_example() {
    let data = [
        32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17,
    ];
    let want = [196, 35, 39, 119, 235, 215, 231, 226, 93, 23];
    assert_eq!(ec_codewords(&data, 10), want);
}

#[test]
fn format_and_version_bits_match_the_standard_tables() {
    assert_eq!(format_bits(0), 0b101010000010010, "M, mask 0");
    assert_eq!(format_bits(5), 0b100000011001110, "M, mask 5");
    assert_eq!(version_bits(7), 0b000111110010010100);
    assert_eq!(tables::alignment(7), [6, 22, 38]);
    assert_eq!(tables::alignment(20), [6, 34, 62, 90]);
}

#[test]
fn block_tables_fill_every_version_exactly() {
    for v in 1..=tables::MAX_VERSION {
        let (ec, lens) = blocks(v);
        let total: usize = lens.iter().map(|l| l + ec).sum();
        assert_eq!(total, tables::raw_modules(v) / 8, "version {v}");
    }
}

#[test]
fn byte_capacities_match_the_published_m_column() {
    for (v, cap) in [
        (1u8, 14usize),
        (2, 26),
        (5, 84),
        (7, 122),
        (10, 213),
        (20, 666),
    ] {
        assert_eq!(
            Qr::encode(&vec![b'a'; cap]).unwrap().version,
            v,
            "{cap} bytes"
        );
        if v < 20 {
            assert_eq!(Qr::encode(&vec![b'a'; cap + 1]).unwrap().version, v + 1);
        }
    }
    assert_eq!(Qr::encode(&[0u8; 667]), Err(TooLong));
}

#[test]
fn every_symbol_decodes_back_to_its_input() {
    let link = "https://nocturne.example/admin/link#".to_string() + &"5f".repeat(32);
    let mut inputs: Vec<Vec<u8>> = vec![b"Nocturne".to_vec(), link.into_bytes()];
    for len in [0usize, 1, 13, 14, 15, 60, 100, 200, 300, 666] {
        inputs.push((0..len).map(|i| (i * 37 % 251) as u8).collect());
    }
    for data in inputs {
        let q = Qr::encode(&data).unwrap();
        assert_eq!(decode(&q), data, "version {}", q.version);
    }
}

/// "Nocturne" as 1-M; this exact symbol was decoded by jsQR when the encoder landed.
const GOLDEN: [&str; 21] = include!("qr_golden.in");

#[test]
fn nocturne_matches_the_golden_symbol_and_svg_is_inert() {
    let q = Qr::encode(b"Nocturne").unwrap();
    let rows: Vec<String> = (0..q.size)
        .map(|y| {
            (0..q.size)
                .map(|x| if q.get(x, y) { '#' } else { '.' })
                .collect()
        })
        .collect();
    assert_eq!(rows, GOLDEN);
    let svg = q.svg();
    assert!(svg.starts_with("<svg ") && svg.contains("viewBox=\"0 0 29 29\""));
    for bad in ["<script", "href", "on", "style", "#"] {
        assert!(!svg.to_lowercase().contains(&format!(" {bad}")), "{bad}");
    }
}
