//! DS-99: a dependency-free JS minifier for the served islands. Comments, indentation,
//! trailing and repeated blank space go; every line break between tokens is kept (ASI
//! stays exact) and strings, template text and regex literals are copied verbatim. No
//! renaming: the token stream is unchanged (checked against acorn over every module).

/// Words after which a `/` starts a regex literal, not a division.
const KEYWORDS: &str =
    "return typeof case do else in of new delete void throw yield await instanceof";

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || !c.is_ascii()
}

struct Min {
    out: String,
    gap: Option<char>,
}

impl Min {
    /// Emit the pending gap (one `\n` or a needed ` `) before `c`.
    fn flush(&mut self, c: char) {
        let last = self.out.chars().next_back();
        match (self.gap.take(), last) {
            (_, None) | (None, _) => {}
            (Some('\n'), Some(l)) if l != '\n' => self.out.push('\n'),
            (Some(' '), Some(l))
                if (word(l) && word(c)) || ("+-".contains(l) && "+-".contains(c)) =>
            {
                self.out.push(' ')
            }
            _ => {}
        }
    }

    /// Does a `/` here open a regex literal?
    fn regex_here(&self) -> bool {
        let t = self.out.trim_end();
        match t.chars().next_back() {
            None => true,
            Some(c) if "(,=:[!&|?{};+-*%<>~^".contains(c) || c == '}' => true,
            Some(c) if word(c) => {
                let w = t.rsplit(|c: char| !word(c)).next().unwrap_or("");
                KEYWORDS.split(' ').any(|k| k == w)
            }
            _ => false,
        }
    }
}

/// `js` minified as described in the module docs.
pub fn minify_js(js: &str) -> String {
    let s: Vec<char> = js.chars().collect();
    let mut m = Min {
        out: String::with_capacity(js.len()),
        gap: None,
    };
    let mut tpl: Vec<usize> = Vec::new();
    let mut text = false;
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied();
        if text {
            m.out.push(c);
            match c {
                '\\' => {
                    m.out.extend(next);
                    i += 1;
                }
                '`' => text = false,
                '$' if next == Some('{') => {
                    m.out.push('{');
                    i += 1;
                    tpl.push(0);
                    text = false;
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        match c {
            '\n' => m.gap = Some('\n'),
            c if c.is_whitespace() => {
                m.gap.get_or_insert(' ');
            }
            '/' if next == Some('/') => {
                while i + 1 < s.len() && s[i + 1] != '\n' {
                    i += 1;
                }
            }
            '/' if next == Some('*') => {
                let end =
                    (i + 2..s.len().saturating_sub(1)).find(|&j| s[j] == '*' && s[j + 1] == '/');
                let end = end.map_or(s.len(), |j| j + 1);
                // A comment holding a line break still ends the line for ASI.
                let nl = s[i..end.min(s.len())].contains(&'\n');
                m.gap = Some(if nl { '\n' } else { m.gap.unwrap_or(' ') });
                i = end;
            }
            '\'' | '"' | '/' if c != '/' || m.regex_here() => {
                m.flush(c);
                m.out.push(c);
                let mut class = false;
                i += 1;
                while i < s.len() {
                    let d = s[i];
                    m.out.push(d);
                    if d == '\\' {
                        m.out.extend(s.get(i + 1));
                        i += 1;
                    } else if c == '/' && (d == '[' || d == ']') {
                        class = d == '[';
                    } else if d == c && !class {
                        break;
                    }
                    i += 1;
                }
            }
            '`' => {
                m.flush(c);
                m.out.push(c);
                text = true;
            }
            '{' | '}' if !tpl.is_empty() => {
                m.flush(c);
                m.out.push(c);
                let top = tpl.last_mut().unwrap();
                if c == '{' {
                    *top += 1;
                } else if *top == 0 {
                    tpl.pop();
                    text = true;
                } else {
                    *top -= 1;
                }
            }
            c => {
                m.flush(c);
                m.out.push(c);
            }
        }
        i += 1;
    }
    if !m.out.is_empty() && js.ends_with('\n') {
        m.out.push('\n');
    }
    m.out
}
