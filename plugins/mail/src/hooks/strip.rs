//! HTML -> plain text, server-side, with no sanitizer crate: every tag and attribute is
//! dropped (so `on*=` handlers and `javascript:` URLs go with them), script-like
//! elements lose their content too, block tags become line breaks. `&lt;`/`&gt;` stay
//! encoded so the output never carries markup.

/// Elements whose content is not text a reader should see.
const DROP: &str =
    "script style head title noscript template svg math iframe object embed textarea select";
/// Elements that break a line.
const BLOCK: &str =
    "p div br li tr h1 h2 h3 h4 h5 h6 blockquote pre table ul ol hr section article header footer";

/// Reduce `html` to readable plain text.
pub fn to_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        decode_into(&mut out, &rest[..lt]);
        rest = &rest[lt..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |e| &rest[e + 3..]);
            continue;
        }
        let starts_tag = rest[1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || "/!?".contains(c));
        if !starts_tag {
            out.push_str("&lt;");
            rest = &rest[1..];
            continue;
        }
        let end = tag_end(rest);
        let (closing, name) = tag_name(&rest[1..end]);
        rest = rest.get(end + 1..).unwrap_or("");
        if !closing && is(DROP, &name) {
            rest = skip_element(rest, &name);
        } else if is(BLOCK, &name) {
            out.push('\n');
        }
    }
    decode_into(&mut out, rest);
    tidy(&out)
}

fn is(list: &str, name: &str) -> bool {
    list.split_whitespace().any(|n| n == name)
}

/// Index of the `>` closing the tag at the start of `s` (quotes respected), or the end.
fn tag_end(s: &str) -> usize {
    let mut quote = None;
    for (i, b) in s.bytes().enumerate().skip(1) {
        match (quote, b) {
            (None, b'"' | b'\'') => quote = Some(b),
            (Some(q), _) if q == b => quote = None,
            (None, b'>') => return i,
            _ => {}
        }
    }
    s.len()
}

fn tag_name(tag: &str) -> (bool, String) {
    let t = tag.trim_start();
    let closing = t.starts_with('/');
    let name = t.trim_start_matches('/');
    let name = name.chars().take_while(char::is_ascii_alphanumeric);
    (closing, name.collect::<String>().to_ascii_lowercase())
}

/// Skip past `</name ...>`; an unclosed element swallows the rest.
fn skip_element<'a>(s: &'a str, name: &str) -> &'a str {
    let lower = s.to_ascii_lowercase();
    let Some(at) = lower.find(&format!("</{name}")) else {
        return "";
    };
    let tail = &s[at..];
    tail.find('>').map_or("", |e| &tail[e + 1..])
}

/// Decode the harmless entities; `&lt;`, `&gt;` and unknown ones stay as written.
fn decode_into(out: &mut String, text: &str) {
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let semi = rest.find(';').filter(|&i| i <= 10);
        let Some(semi) = semi else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        match entity(&rest[1..semi]) {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=semi]),
        }
        rest = &rest[semi + 1..];
    }
    out.push_str(rest);
}

fn entity(name: &str) -> Option<char> {
    let c = match name {
        "amp" => '&',
        "nbsp" => ' ',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let n = name.strip_prefix('#')?;
            let code = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    let markup = c == '<' || c == '>' || (c.is_control() && c != '\n' && c != '\t');
    (!markup).then_some(c)
}

/// Collapse spaces within lines and runs of blank lines.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        blank = 0;
        out.push_str(&words.join(" "));
    }
    out
}
