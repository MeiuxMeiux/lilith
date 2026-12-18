//! Generators for prop_multipart (REL-16): token soup, boundaries, well-formed bodies.
use super::Rng;

/// One part as the reader should return it: (name, data, filename).
pub type Want = (String, Vec<u8>, Option<String>);

const NAMES: [&str; 6] = ["shot", "file", "title", "a", "", "x y"];

pub fn word(r: &mut Rng, alpha: &[u8], max: usize) -> String {
    let n = 1 + r.below(max);
    (0..n).map(|_| *r.pick(alpha) as char).collect()
}

/// Bytes biased toward the tokens the reader looks for.
pub fn soup(r: &mut Rng, b: &str) -> Vec<u8> {
    let toks: [&[u8]; 8] = [
        b"\r\n",
        b"--",
        b.as_bytes(),
        b"\r\n\r\n",
        b"\"",
        b"Content-Disposition: form-data; name=\"",
        b"; filename=\"",
        b"\xff",
    ];
    let mut out = Vec::new();
    for _ in 0..r.below(40) {
        if r.one_in(3) {
            out.push(r.next() as u8);
        } else {
            let t = *r.pick(&toks);
            out.extend_from_slice(t);
        }
    }
    out
}

/// A well-formed body: (body, the parts it holds).
pub fn body(r: &mut Rng, b: &str, k: usize) -> (Vec<u8>, Vec<Want>) {
    let mut out = Vec::new();
    let mut parts = Vec::new();
    let stop = format!("\r\n--{b}").into_bytes();
    for i in 0..k {
        let name = format!("{}{i}", r.pick(&NAMES));
        let filename = r.one_in(2).then(|| word(r, b"abc.-_ 09", 12));
        let mut data: Vec<u8> = (0..r.below(64)).map(|_| r.next() as u8).collect();
        if data.windows(stop.len()).any(|w| w == stop.as_slice()) {
            data.clear();
        }
        out.extend_from_slice(
            format!("--{b}\r\nContent-Disposition: form-data; name=\"{name}\"").as_bytes(),
        );
        if let Some(f) = &filename {
            out.extend_from_slice(format!("; filename=\"{f}\"").as_bytes());
        }
        out.extend_from_slice(b"\r\nContent-Type: application/octet-stream\r\n\r\n");
        out.extend_from_slice(&data);
        out.extend_from_slice(b"\r\n");
        parts.push((name, data, filename));
    }
    out.extend_from_slice(format!("--{b}--\r\n").as_bytes());
    (out, parts)
}

pub fn bnd(r: &mut Rng) -> String {
    word(r, b"abcXYZ0129'()+_,-./:=?", 70)
}
