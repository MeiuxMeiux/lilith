//! A minimal multipart/form-data reader (one small upload form; no extra crate).

/// The `(name, filename, body)` parts of a multipart/form-data body.
pub(crate) fn parts<'a>(ct: &str, body: &'a [u8]) -> Vec<(String, String, &'a [u8])> {
    let Some(b) = ct
        .split(';')
        .find_map(|p| p.trim().strip_prefix("boundary="))
    else {
        return Vec::new();
    };
    let delim = format!("--{}", b.trim_matches('"')).into_bytes();
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = find(rest, &delim) {
        let part = &rest[..i];
        rest = &rest[i + delim.len()..];
        let Some(h) = find(part, b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&part[..h]);
        let data = part[h + 4..]
            .strip_suffix(b"\r\n")
            .unwrap_or(&part[h + 4..]);
        let field = |k: &str| {
            let pat = format!("{k}=\"");
            head.split(';').find_map(|p| {
                p.trim()
                    .strip_prefix(&pat)
                    .and_then(|v| v.split('"').next())
                    .map(String::from)
            })
        };
        if let Some(name) = field("name") {
            out.push((name, field("filename").unwrap_or_default(), data));
        }
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}
