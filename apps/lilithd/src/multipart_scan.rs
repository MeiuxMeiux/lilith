//! The multipart scanner: a forward search that only ever moves ahead. It jumps
//! between occurrences of the needle's first byte (`\r`) and compares until the first
//! mismatch. The needles are `\r\n--<boundary>` (the boundary grammar holds no `\r`)
//! and `\r\n\r\n`, so a compare never runs past the next `\r` in the haystack (or
//! 4 bytes): one pass, linear in the body, whatever the client sends.

/// The first `needle` at or after `from`.
pub(super) fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let (&first, rest) = needle.split_first()?;
    let mut i = from;
    loop {
        i += hay.get(i..)?.iter().position(|&b| b == first)?;
        let tail = hay.get(i + 1..i + needle.len())?;
        if rest.iter().zip(tail).all(|(a, b)| a == b) {
            return Some(i);
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use crate::multipart::*;
    use std::time::{Duration, Instant};

    use super::find;

    const B: &str = "----nocturne42";

    fn body(parts: &[(&str, Option<&str>, &[u8])]) -> Vec<u8> {
        let mut v = Vec::new();
        for (name, file, data) in parts {
            let f = file
                .map(|f| format!("; filename=\"{f}\""))
                .unwrap_or_default();
            v.extend(
                format!("--{B}\r\nContent-Disposition: form-data; name=\"{name}\"{f}\r\n\r\n")
                    .bytes(),
            );
            v.extend_from_slice(data);
            v.extend(b"\r\n");
        }
        v.extend(format!("--{B}--\r\n").bytes());
        v
    }

    #[test]
    fn reads_fields_and_files_and_refuses_odd_shapes() {
        assert_eq!(
            boundary(&format!("multipart/form-data; boundary={B}")).as_deref(),
            Some(B)
        );
        assert!(boundary("application/json").is_none());
        let raw: &[u8] = b"wOF2\r\n--not-the-end\x00";
        let m = parse(
            &body(&[("family", None, b"Inter"), ("file", Some("i.woff2"), raw)]),
            B,
        )
        .unwrap();
        assert_eq!(m["family"].data, b"Inter");
        assert_eq!(
            (m["file"].data.as_slice(), m["file"].filename.as_deref()),
            (raw, Some("i.woff2"))
        );
        let dup = body(&[("a", None, b"1"), ("a", None, b"2")]);
        assert!(parse(&dup, B).is_none());
        let l = parse_list(&dup, B, 12).unwrap();
        assert_eq!((l.len(), l[1].1.data.as_slice()), (2, &b"2"[..]));
        assert!(parse_list(&dup, B, 1).is_none());
        let mut trailing = body(&[("a", None, b"1")]);
        trailing.extend(b"junk");
        assert!(parse(&trailing, B).is_none());
        assert!(parse(b"--x\r\n", B).is_none());
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
        let many: Vec<_> = names.iter().map(|n| (*n, None, &b"1"[..])).collect();
        assert!(parse(&body(&many), B).is_none());
    }

    #[test]
    fn find_is_a_forward_scan() {
        assert_eq!(find(b"xx\r\n--ab\r\n--a", b"\r\n--a", 3), Some(8));
        assert_eq!(find(b"\r\r\r\n", b"\r\n", 0), Some(2));
        assert_eq!(find(b"abc", b"abcd", 0), None);
        assert_eq!(find(b"abc", b"c", 9), None);
    }

    #[test]
    fn adversarial_near_misses_finish_under_a_time_bound() {
        let b = "a".repeat(70);
        let near = format!("\r\n--{}b", &b[..69]).into_bytes();
        let mut data = Vec::new();
        while data.len() < 12 * 1024 * 1024 {
            data.extend_from_slice(&near);
            data.extend_from_slice(b"\r\r\n\r");
        }
        let head = format!("--{b}\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\n");
        let mut raw = head.clone().into_bytes();
        raw.extend_from_slice(&data);
        raw.extend(format!("\r\n--{b}--\r\n").bytes());
        let t = Instant::now();
        let got = spans(&raw, &b, 12).unwrap();
        assert_eq!(got[0].data, head.len()..head.len() + data.len());
        // A header block that never ends: refused after 1 KiB, not after the body.
        let mut open = format!("--{b}\r\nX: ").into_bytes();
        open.extend_from_slice(&data);
        assert!(spans(&open, &b, 12).is_none());
        assert!(
            t.elapsed() < Duration::from_secs(3),
            "took {:?}",
            t.elapsed()
        );
    }

    #[test]
    fn part_count_cap_is_exact() {
        let names: Vec<String> = (0..13).map(|i| format!("p{i}")).collect();
        let parts: Vec<_> = names
            .iter()
            .map(|n| (n.as_str(), None, &b"1"[..]))
            .collect();
        assert_eq!(spans(&body(&parts[..12]), B, 12).unwrap().len(), 12);
        assert!(spans(&body(&parts), B, 12).is_none());
        assert!(parse_list(&body(&parts), B, 12).is_none());
    }
}
