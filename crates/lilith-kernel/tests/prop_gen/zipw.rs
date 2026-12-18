//! A hand-rolled zip writer so the suites can say what the `zip` crate's writer refuses
//! to: duplicate names, NUL/backslash/absolute names, symlink modes, lying sizes.
use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};

/// One entry exactly as it lands in the archive.
#[derive(Debug, Clone)]
pub struct E {
    pub name: Vec<u8>,
    /// Bytes as written (already deflated when `method == 8`).
    pub data: Vec<u8>,
    pub method: u16,
    pub crc: u32,
    /// Declared inflated size (may lie).
    pub size: u32,
    /// Unix mode in the high 16 bits of the external attributes (0 = none).
    pub mode: u32,
}

fn crc(b: &[u8]) -> u32 {
    let mut c = Crc::new();
    c.update(b);
    c.sum()
}

/// A stored entry with honest sizes and CRC.
pub fn stored(name: &str, bytes: &[u8]) -> E {
    E {
        name: name.as_bytes().to_vec(),
        data: bytes.to_vec(),
        method: 0,
        crc: crc(bytes),
        size: bytes.len() as u32,
        mode: 0,
    }
}

/// A deflated entry with honest sizes and CRC.
pub fn deflated(name: &str, bytes: &[u8]) -> E {
    let mut w = DeflateEncoder::new(Vec::new(), Compression::best());
    w.write_all(bytes).unwrap();
    E {
        data: w.finish().unwrap(),
        method: 8,
        ..stored(name, bytes)
    }
}

fn u16le(o: &mut Vec<u8>, v: u16) {
    o.extend_from_slice(&v.to_le_bytes());
}
fn u32le(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}

/// Version, flags (bit 11 = UTF-8 names), method, time, date, crc, sizes, name length.
fn common(o: &mut Vec<u8>, e: &E) {
    u16le(o, 20);
    u16le(o, 0x0800);
    u16le(o, e.method);
    u32le(o, 0x0021_0000);
    u32le(o, e.crc);
    u32le(o, e.data.len() as u32);
    u32le(o, e.size);
    u16le(o, e.name.len() as u16);
    u16le(o, 0);
}

/// Local headers + data, central directory, end record. No zip64, no comment.
pub fn build(entries: &[E]) -> Vec<u8> {
    let (mut o, mut cd, mut offs) = (Vec::new(), Vec::new(), Vec::new());
    for e in entries {
        offs.push(o.len() as u32);
        u32le(&mut o, 0x0403_4b50);
        common(&mut o, e);
        o.extend_from_slice(&e.name);
        o.extend_from_slice(&e.data);
    }
    for (e, off) in entries.iter().zip(offs) {
        u32le(&mut cd, 0x0201_4b50);
        u16le(&mut cd, if e.mode != 0 { 0x0314 } else { 20 });
        common(&mut cd, e);
        u16le(&mut cd, 0);
        u32le(&mut cd, 0);
        u32le(&mut cd, e.mode << 16);
        u32le(&mut cd, off);
        cd.extend_from_slice(&e.name);
    }
    let (at, len, n) = (o.len() as u32, cd.len() as u32, entries.len() as u16);
    o.extend_from_slice(&cd);
    u32le(&mut o, 0x0605_4b50);
    u32le(&mut o, 0);
    u16le(&mut o, n);
    u16le(&mut o, n);
    u32le(&mut o, len);
    u32le(&mut o, at);
    u16le(&mut o, 0);
    o
}

/// Offset of the end record's "entries on this disk" field.
pub fn eocd_count_at(zip: &[u8]) -> usize {
    zip.len() - 22 + 8
}
