//! Support-bundle redaction (SECURITY-REVIEW-2 G1/G2): the running user's home
//! directory wholesale (spaces in the name, any case, either slash), then every
//! `home`/`Users` segment of any path, then URL query strings (signed URLs).
//! Lower-casing is ASCII only, so byte offsets stay valid on the original text.

const HOME_ROOTS: [&str; 3] = ["/home/", "/users/", "\\users\\"];

/// Redacts with the home directory of the process (HOME, else USERPROFILE).
pub fn redact(text: &str) -> String {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE"));
    redact_with(text, home.ok().as_deref())
}

pub fn redact_with(text: &str, home: Option<&str>) -> String {
    let mut out = home.map_or_else(|| text.to_owned(), |h| known_home(text, h));
    for root in HOME_ROOTS {
        out = every_root(&out, root);
    }
    out.split(' ').map(query).collect::<Vec<_>>().join(" ")
}

/// Folds case and slash direction without changing any byte length.
fn fold(s: &str) -> String {
    s.to_ascii_lowercase().replace('\\', "/")
}

/// Every copy of `home` becomes its parent plus `<user>`.
fn known_home(text: &str, home: &str) -> String {
    let home = home.trim_end_matches(['/', '\\']);
    let Some(leaf) = home.rfind(['/', '\\']).map(|i| i + 1) else {
        return text.to_owned();
    };
    if leaf >= home.len() || leaf < 2 {
        return text.to_owned(); // "/" or "/x": too short to be a person's home
    }
    let (hay, needle) = (fold(text), fold(home));
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(i) = hay[from..].find(&needle).map(|i| i + from) {
        let end = i + needle.len();
        if text[end..].starts_with(|c: char| c.is_alphanumeric()) {
            out.push_str(&text[from..end]); // a longer name: /home/al is not /home/alice
        } else {
            out.push_str(&text[from..i + leaf]);
            out.push_str("<user>");
        }
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// Every `root` match (any case) loses its next path segment.
fn every_root(text: &str, root: &str) -> String {
    let hay = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(at) = hay[from..].find(root).map(|i| i + from + root.len()) {
        let end = text[at..]
            .find(|c: char| matches!(c, '/' | '\\' | ':' | ';' | '"' | '\'') || c.is_whitespace())
            .map_or(text.len(), |e| at + e);
        out.push_str(&text[from..at]);
        if end > at {
            out.push_str("<user>");
        }
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

fn query(word: &str) -> String {
    match word.find("://").and(word.find('?')) {
        Some(q) => format!("{}?<redacted>", &word[..q]),
        None => word.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::redact_with as r;
    const H: &str = concat!("/ho", "me/");

    #[test]
    fn two_homes_in_one_word_both_go() {
        let t = format!("PATH=a:{H}alice/x:{H}alice/y");
        assert_eq!(r(&t, None), format!("PATH=a:{H}<user>/x:{H}<user>/y"));
    }

    #[test]
    fn a_name_with_a_space_goes_whole_when_it_is_the_home() {
        let t = "open C:\\Users\\First Last\\a.wav now";
        let out = r(t, Some("C:\\Users\\First Last"));
        assert_eq!(out, "open C:\\Users\\<user>\\a.wav now");
    }

    #[test]
    fn windows_paths_match_in_any_case_and_slash() {
        let out = r(
            "c:\\users\\first last\\x c:/USERS/First Last/y",
            Some("C:\\Users\\First Last"),
        );
        assert_eq!(out, "c:\\users\\<user>\\x c:/USERS/<user>/y");
        assert_eq!(r("c:\\users\\bob\\x", None), "c:\\users\\<user>\\x");
        assert_eq!(r(concat!("/USE", "RS/carol/x"), None), "/USERS/<user>/x");
    }

    #[test]
    fn a_longer_name_is_not_mistaken_for_the_home() {
        let out = r(&format!("{H}alice2/x"), Some(&format!("{H}alice")));
        assert_eq!(out, format!("{H}<user>/x"), "still caught by the root rule");
    }

    #[test]
    fn queries_go_and_short_or_missing_homes_are_harmless() {
        assert_eq!(
            r("get https://x.test/a?sig=S1 ok", Some("/")),
            "get https://x.test/a?<redacted> ok"
        );
        assert_eq!(r("plain text", Some("/r")), "plain text");
        assert_eq!(r(H, None), H);
    }
}
