//! SEC-REDACT-KV: secrets inside one space-free token (both halves of `key=value`, quotes,
//! commas, brackets, URLs, repeated pairs) never survive; non-secrets stay readable.
//! Fixtures are made-up strings generated here; nothing is read from disk.

use super::super::redact::line;

const HEX40: &str = "0123456789abcdef0123456789abcdef01234567";
const B64: &str = "Qm9ndXNGaXh0dXJlTm90QUtleUF0QWxsWg==";

#[test]
fn table_of_token_shapes() {
    let cases: Vec<(String, &str)> = vec![
        // The reported shape: secret in the KEY half, no spaces.
        (
            format!("{HEX40}\",\"password=x"),
            "[redacted]\",\"password=[redacted]",
        ),
        (format!("{HEX40}=v"), "[redacted]=v"),
        (format!("id={HEX40}"), "id=[redacted]"),
        (
            "{\"token\":\"hunter2\"}".into(),
            "{\"token\":\"[redacted]\"}",
        ),
        (
            "a=1&token=abc&sig=def&b=2".into(),
            "a=1&token=[redacted]&sig=[redacted]&b=2",
        ),
        (
            "x,password=pw1,user=nocturne".into(),
            "x,password=[redacted],user=nocturne",
        ),
        (
            "https://bob:pw9@localhost:8787/p".into(),
            "https://[redacted]@localhost:8787/p",
        ),
        (
            "/cb?code=1&access_token=zz&state=ok".into(),
            "/cb?code=1&access_token=[redacted]&state=ok",
        ),
        (format!("[{B64}]"), "[[redacted]]"),
        (format!("k:{HEX40},{HEX40}"), "k:[redacted],[redacted]"),
        ("{\"auth\":[\"abc\"]}".into(), "{\"auth\":[\"[redacted]\"]}"),
        ("token = abc".into(), "token = [redacted]"),
        ("fp=1a2b3c4d5e6f7a8b,ok".into(), "fp=****7a8b,ok"),
        // Non-secrets stay readable.
        (
            "lilith 0.4.2 (3f9a1c2) on x86_64".into(),
            "lilith 0.4.2 (3f9a1c2) on x86_64",
        ),
        (
            "open /srv/nocturne/data/logs/server-access.log".into(),
            "open /srv/nocturne/data/logs/server-access.log",
        ),
        (
            "at 12:30:01 status=200 path=/admin".into(),
            "at 12:30:01 status=200 path=/admin",
        ),
    ];
    for (i, want) in &cases {
        assert_eq!(line(i), *want, "{i}");
    }
}

/// xorshift64: deterministic, no dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[(self.next() % xs.len() as u64) as usize]
    }
}

fn secret(r: &mut Rng, b64: bool) -> String {
    let abc: &[u8] = match b64 {
        true => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
        false => b"0123456789abcdef",
    };
    let n = if b64 { 32 } else { 40 };
    let mut s: String = (0..n)
        .map(|_| abc[(r.next() % abc.len() as u64) as usize] as char)
        .collect();
    if b64 {
        s.replace_range(0..1, "Q"); // base64 of real bytes carries upper case
    }
    s
}

#[rustfmt::skip]
const PARTS: &[&str] = &[
    "password=x", "a=1", "\"", "'", "{", "}", "[", "]", "(", ")", "token:", "user=nocturne",
    "https://h.example/p?q=", "/srv/x/", "fp=", "k", "==", "id", "<", ">", "|", "x@", "sig=",
];
const DELIMS: &[&str] = &[
    "", ",", ";", "&", ":", "=", "\"", "\",\"", "/", "?", "\t", "|",
];

#[test]
fn a_planted_secret_at_any_position_never_survives() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    for round in 0..4000 {
        let s = secret(&mut r, round % 2 == 0);
        let n = (r.next() % 6) as usize;
        let at = (r.next() % (n as u64 + 1)) as usize;
        let mut tok = String::new();
        for i in 0..=n {
            if i > 0 {
                tok.push_str(r.pick(DELIMS));
            }
            match i == at {
                true => tok.push_str(&s),
                false => tok.push_str(r.pick(PARTS)),
            }
        }
        let out = line(&tok);
        for w in s.as_bytes().windows(12) {
            let w = std::str::from_utf8(w).unwrap();
            assert!(!out.contains(w), "{w} survived: {tok} -> {out}");
        }
    }
}
