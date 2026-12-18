//! DS-99: a dependency-free CSS minifier for the served base sheet. Only comments and
//! whitespace go; quoted strings are copied verbatim. Spaces that can carry meaning stay
//! (descendant combinators, `calc(a + b)`, `and (`, `0 auto`); they collapse to one.
//! DS-100: also `#[path]`-included by the crate's build.rs, so it stays std-only and free
//! of crate items; the base sheet is minified there and only the result is embedded.

/// Punctuation that never needs a space on either side.
fn tight(c: char) -> bool {
    matches!(c, '{' | '}' | ';' | ',' | '>')
}

/// `css` minus comments, with whitespace runs collapsed or dropped next to [`tight`]
/// chars (and after `:`), and the last `;` of each block dropped.
pub fn minify_css(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut it = css.chars().peekable();
    let mut space = false;
    while let Some(c) = it.next() {
        match c {
            '/' if it.peek() == Some(&'*') => {
                it.next();
                let mut prev = ' ';
                for d in it.by_ref() {
                    if prev == '*' && d == '/' {
                        break;
                    }
                    prev = d;
                }
                space = true;
            }
            c if c.is_whitespace() => space = true,
            '"' | '\'' => {
                push(&mut out, &mut space, c);
                while let Some(d) = it.next() {
                    out.push(d);
                    if d == '\\' {
                        out.extend(it.next());
                    } else if d == c {
                        break;
                    }
                }
            }
            '}' if out.ends_with(';') => {
                out.pop();
                space = false;
                out.push('}');
            }
            c => push(&mut out, &mut space, c),
        }
    }
    out
}

/// Push `c`, first emitting one pending space unless either side is tight.
fn push(out: &mut String, space: &mut bool, c: char) {
    if *space {
        let last = out.chars().next_back();
        if !(tight(c) || last.is_none_or(|l| tight(l) || l == ':')) {
            out.push(' ');
        }
        *space = false;
    }
    out.push(c);
}
