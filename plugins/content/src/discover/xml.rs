//! A tiny escaping XML writer. Element and attribute names are `&'static str` (code,
//! never user text); every text and attribute value goes through [`esc`], which drops
//! characters XML 1.0 cannot carry and escapes `& < > " '`. There is no CDATA and no
//! raw-string method, so `]]>` or `<script>` in a title can only ever come out escaped.

/// Text safe for any feed: control characters (except tab/newline/CR) and the
/// non-characters U+FFFE/U+FFFF removed.
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|&c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .filter(|&c| !matches!(c, '\u{FFFE}' | '\u{FFFF}'))
        .collect()
}

/// Append `s` cleaned and escaped for text or a double-quoted attribute.
fn esc(s: &str, out: &mut String) {
    for c in clean(s).chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
}

/// The writer: open/leaf/empty/close in document order, then [`Xml::finish`].
#[derive(Debug)]
pub struct Xml {
    out: String,
    stack: Vec<&'static str>,
}

impl Default for Xml {
    fn default() -> Self {
        Self::new()
    }
}

impl Xml {
    /// A document with the UTF-8 declaration.
    pub fn new() -> Self {
        Self {
            out: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n".into(),
            stack: Vec::new(),
        }
    }

    fn tag(&mut self, name: &'static str, attrs: &[(&'static str, &str)]) {
        self.out.push('<');
        self.out.push_str(name);
        for (k, v) in attrs {
            self.out.push(' ');
            self.out.push_str(k);
            self.out.push_str("=\"");
            esc(v, &mut self.out);
            self.out.push('"');
        }
    }

    /// Open a container element (closed by [`Xml::close`]).
    pub fn open(&mut self, name: &'static str, attrs: &[(&'static str, &str)]) {
        self.tag(name, attrs);
        self.out.push_str(">\n");
        self.stack.push(name);
    }

    /// `<name attrs>text</name>` on one line.
    pub fn leaf(&mut self, name: &'static str, attrs: &[(&'static str, &str)], text: &str) {
        self.tag(name, attrs);
        self.out.push('>');
        esc(text, &mut self.out);
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push_str(">\n");
    }

    /// `<name attrs/>`.
    pub fn empty(&mut self, name: &'static str, attrs: &[(&'static str, &str)]) {
        self.tag(name, attrs);
        self.out.push_str("/>\n");
    }

    /// Close the innermost open element (no-op when none is open).
    pub fn close(&mut self) {
        if let Some(name) = self.stack.pop() {
            self.out.push_str("</");
            self.out.push_str(name);
            self.out.push_str(">\n");
        }
    }

    /// Close everything still open and return the document.
    pub fn finish(mut self) -> String {
        while !self.stack.is_empty() {
            self.close();
        }
        self.out
    }
}
