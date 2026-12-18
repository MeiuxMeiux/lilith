//! A minimal ustar writer for `doctor bundle`: regular in-memory members only, no
//! compression, no dependency. The archive is written with `create_new`, so an existing
//! file is never overwritten.

use std::io::Write;
use std::path::Path;

fn octal(buf: &mut [u8], v: u64) {
    let s = format!("{v:0w$o}", w = buf.len() - 1);
    buf[..s.len()].copy_from_slice(s.as_bytes());
}

fn header(name: &str, size: u64, mtime: u64) -> [u8; 512] {
    let mut h = [0u8; 512];
    let n = name.as_bytes();
    h[..n.len().min(100)].copy_from_slice(&n[..n.len().min(100)]);
    octal(&mut h[100..108], 0o600);
    octal(&mut h[108..116], 0);
    octal(&mut h[116..124], 0);
    octal(&mut h[124..136], size);
    octal(&mut h[136..148], mtime);
    h[156] = b'0';
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[148..156].copy_from_slice(b"        ");
    let sum: u64 = h.iter().map(|b| u64::from(*b)).sum();
    let s = format!("{sum:06o}\0 ");
    h[148..156].copy_from_slice(s.as_bytes());
    h
}

/// The archive bytes for `members` (name, contents).
pub fn build(members: &[(String, Vec<u8>)], mtime: u64) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, body) in members {
        out.extend_from_slice(&header(name, body.len() as u64, mtime));
        out.extend_from_slice(body);
        let pad = (512 - body.len() % 512) % 512;
        out.extend(std::iter::repeat_n(0u8, pad));
    }
    out.extend(std::iter::repeat_n(0u8, 1024));
    out
}

/// Write `bytes` to a NEW file at `path` (mode 0600); refuses if anything is there.
pub fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Split an archive back into members (tests and the leak scan).
#[cfg(test)]
pub fn members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 512 <= bytes.len() && bytes[at] != 0 {
        let h = &bytes[at..at + 512];
        let name = String::from_utf8_lossy(&h[..100])
            .trim_end_matches('\0')
            .to_string();
        let size_s = String::from_utf8_lossy(&h[124..135]).to_string();
        let size = usize::from_str_radix(size_s.trim_matches(['\0', ' ']), 8).unwrap_or(0);
        let start = at + 512;
        let end = (start + size).min(bytes.len());
        out.push((name, bytes[start..end].to_vec()));
        at = start + size.div_ceil(512) * 512;
    }
    out
}
