//! BETA-UP-02 (SECURITY-REVIEW-1 U6): woff2 structure is checked before anything is
//! stored. Header (magic, length = file size, reserved 0, single-face flavor), sane
//! numTables, a table directory that parses inside the file with unique tags, the
//! compressed block and the optional metadata/private blocks in bounds and in order,
//! and every size claim under [`MAX_SFNT`]. The brotli stream is then decoded with its
//! output bounded by the directory's own total (itself capped): it must yield exactly
//! that many bytes, never more. Each refusal is a stable reason code.

use std::io::Read;

/// Cap on any decoded or reconstructed size a woff2 may claim (32 MiB): a large CJK
/// face fits, a decompression bomb does not.
pub const MAX_SFNT: u64 = 32 * 1024 * 1024;
const MAX_TABLES: u16 = 64;
const HEADER: usize = 48;
const GLYF: u32 = u32::from_be_bytes(*b"glyf");
const LOCA: u32 = u32::from_be_bytes(*b"loca");
/// Single-face flavors: TrueType, CFF ("OTTO"), Apple "true".
const FLAVORS: [u32; 3] = [0x0001_0000, 0x4F54_544F, 0x7472_7565];

/// The 63 known tags of the woff2 table directory, in spec order (flags bits 0-5).
const KNOWN: &[u8; 252] =
    b"cmapheadhheahmtxmaxpnameOS/2postcvt fpgmglyflocaprepCFF VORGEBDTEBLCgasphdmxkernLTSH\
    PCLTVDMXvheavmtxBASEGDEFGPOSGSUBEBSCJSTFMATHCBDTCBLCCOLRCPALSVG sbixacntavarbdatbloc\
    bslncvarfdscfeatfmtxfvargvarhstyjustlcarmortmorxopbdproptrakZapfSilfGlatGlocFeatSill";

/// A refusal: the stable JSON reason code (`woff2_header`, `woff2_num_tables`,
/// `woff2_directory`, `woff2_bounds`, `woff2_too_big`, `woff2_brotli`).
pub type Bad = &'static str;
pub const TOO_BIG: Bad = "woff2_too_big";
const HDR: Bad = "woff2_header";
const DIR: Bad = "woff2_directory";
const BOUNDS: Bad = "woff2_bounds";

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// UIntBase128: at most 5 bytes, no leading zero byte, no u32 overflow.
fn base128(b: &[u8], at: &mut usize) -> Result<u32, Bad> {
    let mut v: u32 = 0;
    for i in 0..5 {
        let c = *b.get(*at).ok_or(DIR)?;
        *at += 1;
        if (i == 0 && c == 0x80) || v & 0xFE00_0000 != 0 {
            return Err(DIR);
        }
        v = (v << 7) | u32::from(c & 0x7F);
        if c & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(DIR)
}

/// Check `b` (already typed `wOF2` by magic) end to end; Ok means safe to store.
pub fn check(b: &[u8]) -> Result<(), Bad> {
    if b.len() < HEADER || &b[..4] != b"wOF2" || u32_at(b, 8) as usize != b.len() {
        return Err(HDR);
    }
    let flavor = u32_at(b, 4);
    if !FLAVORS.contains(&flavor) || u16_at(b, 14) != 0 {
        return Err(HDR); // ttcf collections and unknown flavors are refused
    }
    let n = u16_at(b, 12);
    if !(1..=MAX_TABLES).contains(&n) {
        return Err("woff2_num_tables");
    }
    if u64::from(u32_at(b, 16)) > MAX_SFNT {
        return Err(TOO_BIG); // totalSfntSize
    }
    let (mut at, mut tags, mut stored, mut orig) = (HEADER, Vec::new(), 0u64, 0u64);
    let mut glyf_loca = [None, None];
    for _ in 0..n {
        let flags = *b.get(at).ok_or(DIR)?;
        at += 1;
        let tag = match flags & 0x3F {
            63 => {
                let t = b.get(at..at + 4).ok_or(DIR)?;
                at += 4;
                u32_at(t, 0)
            }
            i => u32_at(KNOWN, usize::from(i) * 4),
        };
        if tags.contains(&tag) {
            return Err(DIR);
        }
        tags.push(tag);
        let version = flags >> 6;
        let o = base128(b, &mut at)?;
        let gl = tag == GLYF || tag == LOCA;
        let transformed = if gl { version == 0 } else { version != 0 };
        let len = if transformed { base128(b, &mut at)? } else { o };
        if gl {
            glyf_loca[usize::from(tag == LOCA)] = Some(transformed);
            if tag == LOCA && transformed && len != 0 {
                return Err(DIR);
            }
        }
        stored += u64::from(len);
        orig += u64::from(o);
    }
    if glyf_loca[0] != glyf_loca[1] {
        return Err(DIR); // glyf and loca come and transform together
    }
    if stored == 0 || stored > MAX_SFNT || orig > MAX_SFNT {
        return Err(if stored == 0 { DIR } else { TOO_BIG });
    }
    let data_end = blocks(b, at)?;
    let mut out = Vec::new();
    brotli_decompressor::Decompressor::new(&b[at..data_end], 4096)
        .take(stored + 1)
        .read_to_end(&mut out)
        .map_err(|_| "woff2_brotli")?;
    match (out.len() as u64).cmp(&stored) {
        std::cmp::Ordering::Equal => Ok(()),
        std::cmp::Ordering::Greater => Err(TOO_BIG),
        std::cmp::Ordering::Less => Err("woff2_brotli"),
    }
}

/// The compressed block starts at `at`; it, then metadata, then private data must sit
/// inside the file in that order, the optional blocks 4-aligned. Returns its end.
fn blocks(b: &[u8], at: usize) -> Result<usize, Bad> {
    let len = b.len() as u64;
    let data_end = at as u64 + u64::from(u32_at(b, 20));
    if u32_at(b, 20) == 0 || data_end > len {
        return Err(BOUNDS);
    }
    if u64::from(u32_at(b, 36)) > MAX_SFNT {
        return Err(TOO_BIG); // metaOrigLength
    }
    let mut floor = data_end;
    for (off, size) in [(28, 32), (40, 44)] {
        let (o, s) = (u64::from(u32_at(b, off)), u64::from(u32_at(b, size)));
        if s == 0 {
            continue;
        }
        if o < floor || o % 4 != 0 || o + s > len {
            return Err(BOUNDS);
        }
        floor = o + s;
    }
    Ok(data_end as usize)
}
