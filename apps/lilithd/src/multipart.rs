//! A strict, small multipart/form-data reader for uploads (no new dependency).
//! The whole body is already in memory and capped by the route; this only splits it,
//! in one linear pass ([`scan::find`]; a header search never looks past 1 KiB).
//! Refuses: no or odd boundary, a part without `name`, too many parts, duplicate names
//! ([`parse_list`] and [`spans`] allow them), header blocks over 1 KiB, and trailing
//! non-whitespace.

use std::collections::BTreeMap;
use std::ops::Range;

#[path = "multipart_scan.rs"]
mod scan;
use scan::find;

const MAX_PARTS: usize = 8;
const MAX_HEAD: usize = 1024;

/// One part: its bytes and the client-sent file name (display only, never a path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub data: Vec<u8>,
    pub filename: Option<String>,
}

/// The boundary from a `multipart/form-data; boundary=...` content type.
pub fn boundary(content_type: &str) -> Option<String> {
    let (kind, rest) = content_type.split_once(';')?;
    if !kind.trim().eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    let b = rest
        .split(';')
        .find_map(|p| p.trim().strip_prefix("boundary="))?;
    let b = b.trim_matches('"');
    let ok = (1..=70).contains(&b.len())
        && b.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"'()+_,-./:=? ".contains(&c));
    ok.then(|| b.to_string())
}

/// One part as a byte range of the body (no copy) plus its names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub name: String,
    pub data: Range<usize>,
    pub filename: Option<String>,
}

/// `name="x"` / `filename="y"` from a Content-Disposition line (quoted values only).
fn param(line: &str, key: &str) -> Option<String> {
    let at = line.find(&format!("; {key}=\""))? + key.len() + 4;
    let end = line[at..].find('"')?;
    Some(line[at..at + end].to_string())
}

/// Split `body` into named parts, or `None` when it is not well-formed (at most
/// `MAX_PARTS` parts, duplicate names refused).
pub fn parse(body: &[u8], boundary: &str) -> Option<BTreeMap<String, Part>> {
    let mut out = BTreeMap::new();
    for (name, part) in parse_list(body, boundary, MAX_PARTS)? {
        if out.insert(name, part).is_some() {
            return None;
        }
    }
    Some(out)
}

/// Like [`parse`] but in order, with repeated names allowed (e.g. several `shot`
/// files) and at most `max_parts` parts. Every other refusal is the same.
pub fn parse_list(body: &[u8], boundary: &str, max_parts: usize) -> Option<Vec<(String, Part)>> {
    let spans = spans(body, boundary, max_parts)?.into_iter();
    let part = |s: Span| {
        let data = body[s.data].to_vec();
        (
            s.name,
            Part {
                data,
                filename: s.filename,
            },
        )
    };
    Some(spans.map(part).collect())
}

/// [`parse_list`] as ranges into `body`, for callers that slice without copying.
pub fn spans(body: &[u8], boundary: &str, max_parts: usize) -> Option<Vec<Span>> {
    let delim = format!("--{boundary}").into_bytes();
    let next = format!("\r\n--{boundary}").into_bytes();
    let mut at = body.starts_with(&delim).then_some(delim.len())?;
    let mut out = Vec::new();
    loop {
        if body.get(at..at + 2)? == b"--" {
            let tail = body.get(at + 2..)?;
            return tail.iter().all(u8::is_ascii_whitespace).then_some(out);
        }
        if body.get(at..at + 2)? != b"\r\n" || out.len() >= max_parts {
            return None;
        }
        let window = &body[..body.len().min(at + 2 + MAX_HEAD + 4)];
        let head_end = find(window, b"\r\n\r\n", at + 2)?;
        if head_end - at > MAX_HEAD {
            return None;
        }
        let head = std::str::from_utf8(&body[at + 2..head_end]).ok()?;
        let disp = head.split("\r\n").find(|l| {
            l.to_ascii_lowercase()
                .starts_with("content-disposition: form-data")
        })?;
        let name = param(disp, "name")?;
        let data_start = head_end + 4;
        let data_end = find(body, &next, data_start)?;
        let filename = param(disp, "filename");
        out.push(Span {
            name,
            data: data_start..data_end,
            filename,
        });
        at = data_end + next.len();
    }
}
