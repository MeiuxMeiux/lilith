//! Recorded fixtures: tests replay responses from disk and never touch the network.
//! One file per (method, url): `<METHOD>_<url as [A-Za-z0-9.-_]>-<fnv64>.http`, text:
//!   line 1: `status <code>`; then `name: value` header lines; a blank line; the body.
//! Recording never overwrites: an existing fixture is an error, not a replacement.
//! Secret values echoed in a response are written as `lilith-secret-ref:<name>` (so an
//! echoed `Bearer <token>` is stored in the ref form `Bearer lilith-secret-ref:<name>`);
//! secret form values (DS-43) are scrubbed the same way.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::EgressError;
use crate::secret_hdr::{scrub_pairs, SecretHeader};
use crate::transport::{Request, Response};

/// Fixture path for one request.
pub fn fixture_path(dir: &Path, method: &str, url: &str) -> PathBuf {
    let key = format!("{method} {url}");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let clean: String = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    dir.join(format!("{method}_{clean}-{h:016x}.http"))
}

/// Load the recorded response for (method, url), capped at `max_bytes` of body.
pub fn load(dir: &Path, method: &str, url: &str, max_bytes: u64) -> Result<Response, EgressError> {
    let path = fixture_path(dir, method, url);
    let raw = fs::read(&path).map_err(|_| EgressError::NoFixture(format!("{method} {url}")))?;
    let split = find_blank(&raw).ok_or_else(|| bad(&path, "no blank line after headers"))?;
    let head = std::str::from_utf8(&raw[..split.0]).map_err(|_| bad(&path, "head not utf-8"))?;
    let body = raw[split.1..].to_vec();
    if body.len() as u64 > max_bytes {
        return Err(EgressError::TooLarge(max_bytes));
    }
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|l| l.strip_prefix("status "))
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| bad(&path, "first line must be `status <code>`"))?;
    let mut headers = Vec::new();
    for l in lines {
        let (k, v) = l
            .split_once(':')
            .ok_or_else(|| bad(&path, "header line without ':'"))?;
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    Ok(Response {
        status,
        url: url.to_string(),
        headers,
        body,
    })
}

/// Write a new fixture for (method, url). Fails if one already exists.
pub fn save(dir: &Path, method: &str, resp: &Response) -> Result<PathBuf, EgressError> {
    write(dir, method, resp, &[])
}

/// Record mode: like [`save`], with `req`'s secret values replaced by their refs.
pub fn record(dir: &Path, req: &Request, resp: &Response) -> Result<PathBuf, EgressError> {
    let mut pairs: Vec<(&str, &str)> = req.secrets().iter().map(SecretHeader::pair).collect();
    pairs.extend(req.form().into_iter().flat_map(|f| f.secret_pairs()));
    write(dir, req.method.as_str(), resp, &pairs)
}

fn write(
    dir: &Path,
    method: &str,
    resp: &Response,
    secrets: &[(&str, &str)],
) -> Result<PathBuf, EgressError> {
    let path = fixture_path(dir, method, &resp.url);
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| bad(&path, &e.to_string()))?;
    let mut head = format!("status {}\n", resp.status);
    for (k, v) in &resp.headers {
        head.push_str(&format!("{k}: {v}\n"));
    }
    head.push('\n');
    let (head, body) = (
        scrub_pairs(head.as_bytes(), secrets),
        scrub_pairs(&resp.body, secrets),
    );
    f.write_all(&head)
        .and_then(|()| f.write_all(&body))
        .map_err(|e| bad(&path, &e.to_string()))?;
    Ok(path)
}

/// (end of head, start of body) for the first "\n\n" or "\r\n\r\n".
fn find_blank(raw: &[u8]) -> Option<(usize, usize)> {
    let lf = raw
        .windows(2)
        .position(|w| w == b"\n\n")
        .map(|i| (i, i + 2));
    let crlf = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| (i, i + 4));
    match (lf, crlf) {
        (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
        (a, b) => a.or(b),
    }
}

fn bad(path: &Path, why: &str) -> EgressError {
    EgressError::Fixture(format!("{}: {why}", path.display()))
}
