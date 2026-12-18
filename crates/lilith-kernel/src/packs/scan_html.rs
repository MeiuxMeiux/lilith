//! Markup helpers for scan: entity decoding, squashed URL text, event-handler finder.

/// HTML whitespace (form feed included): every one separates attributes.
pub(super) const WS: &[u8] = b" \t\n\x0c\r";

/// Named entities a scheme or URL could hide behind (lowercase: text is lowercased first).
#[rustfmt::skip]
const NAMED: &[(&str, char)] = &[
    ("tab", '\t'), ("newline", '\n'), ("colon", ':'), ("sol", '/'), ("bsol", '\\'),
    ("lpar", '('), ("rpar", ')'), ("period", '.'), ("comma", ','), ("semi", ';'),
    ("amp", '&'), ("quot", '"'), ("apos", '\''), ("lt", '<'), ("gt", '>'), ("equals", '='),
    ("num", '#'), ("excl", '!'), ("commat", '@'), ("nbsp", ' '), ("hyphen", '-'),
];

/// Decode named and numeric entities once, as a browser does. A named entity we do not
/// know is dropped, so nothing can hide behind one (fail closed: only adds refusals).
pub(super) fn decode(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        match entity(tail) {
            Some((c, used)) => {
                out.extend(c);
                rest = tail[used..].strip_prefix(';').unwrap_or(&tail[used..]);
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The entity at the start of `tail` (after `&`): its char (None = drop) and bytes used.
fn entity(tail: &str) -> Option<(Option<char>, usize)> {
    if let Some(num) = tail.strip_prefix('#') {
        let (hex, digits) = match num.strip_prefix(['x', 'X']) {
            Some(h) => (true, h),
            None => (false, num),
        };
        let ok = |b: &u8| {
            if hex {
                b.is_ascii_hexdigit()
            } else {
                b.is_ascii_digit()
            }
        };
        let n = digits.bytes().take_while(ok).count();
        let c = u32::from_str_radix(&digits[..n], if hex { 16 } else { 10 }).ok()?;
        return Some((char::from_u32(c), tail.len() - digits.len() + n)).filter(|_| n > 0);
    }
    let n = tail.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let name = tail[..n].to_ascii_lowercase();
    let c = NAMED.iter().find(|(k, _)| *k == name).map(|(_, c)| *c);
    (n > 0).then_some((c, n))
}

/// Entities decoded, lowercased, whitespace and control chars dropped, as browsers do in URLs.
pub(super) fn squash(t: &str) -> String {
    decode(t)
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .flat_map(char::to_lowercase)
        .collect()
}

/// An `on<letters>=` attribute inside any `<...>` tag.
pub(super) fn has_handler(t: &str) -> bool {
    let b = t.as_bytes();
    let mut in_tag = false;
    for i in 0..b.len() {
        match b[i] {
            b'<' => in_tag = true,
            b'>' => in_tag = false,
            b'o' if in_tag && i > 0 && (WS.contains(&b[i - 1]) || b"/\"'".contains(&b[i - 1])) => {
                if b.get(i + 1) != Some(&b'n') {
                    continue;
                }
                let mut j = i + 2;
                while j < b.len() && b[j].is_ascii_alphabetic() {
                    j += 1;
                }
                while j < b.len() && WS.contains(&b[j]) {
                    j += 1;
                }
                if j > i + 2 && b.get(j) == Some(&b'=') {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// CSS escapes decoded per CSS Syntax: 1-6 hex digits plus one optional whitespace (CRLF is
/// one); NUL, surrogate or past U+10FFFF -> U+FFFD; backslash-newline dropped; backslash +
/// any other char is that char; a trailing backslash is U+FFFD. Only adds refusals.
pub(super) fn css_unescape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.peek().copied() {
            None => out.push('\u{fffd}'),
            Some('\n' | '\x0c') => drop(it.next()),
            Some('\r') => drop((it.next(), it.next_if_eq(&'\n'))),
            Some(h) if h.is_ascii_hexdigit() => {
                let mut v = 0u32;
                for _ in 0..6 {
                    match it.next_if(char::is_ascii_hexdigit) {
                        Some(d) => v = v * 16 + d.to_digit(16).unwrap_or(0),
                        None => break,
                    }
                }
                if it.next_if_eq(&'\r').is_some() {
                    it.next_if_eq(&'\n');
                } else {
                    it.next_if(|c| matches!(c, ' ' | '\t' | '\n' | '\x0c'));
                }
                out.push(
                    char::from_u32(v)
                        .filter(|&c| c != '\0')
                        .unwrap_or('\u{fffd}'),
                );
            }
            Some(o) => {
                it.next();
                out.push(o);
            }
        }
    }
    out
}
