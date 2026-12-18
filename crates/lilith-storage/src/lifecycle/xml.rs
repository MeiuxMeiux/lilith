//! A tiny escaping XML writer: two-space indent, `\n` line ends, deterministic output.
//! Every text value goes through [`esc`]; element names are static strings.

/// Escape text content (`& < > " '`) and drop control characters XML 1.0 forbids.
pub fn esc(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Line-oriented writer.
#[derive(Debug, Default)]
pub struct Xml {
    out: String,
    depth: usize,
}

impl Xml {
    /// Start a document with the XML declaration.
    pub fn doc() -> Self {
        let mut x = Self::default();
        x.out
            .push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        x
    }

    fn line(&mut self, s: &str) {
        self.out.push_str(&"  ".repeat(self.depth));
        self.out.push_str(s);
        self.out.push('\n');
    }

    /// `<name attrs>` and indent.
    pub fn open(&mut self, name: &'static str, attrs: &str) {
        self.line(&format!("<{name}{attrs}>"));
        self.depth += 1;
    }

    /// Dedent and `</name>`.
    pub fn close(&mut self, name: &'static str) {
        self.depth = self.depth.saturating_sub(1);
        self.line(&format!("</{name}>"));
    }

    /// `<name>escaped text</name>` on one line.
    pub fn text(&mut self, name: &'static str, v: &str) {
        self.line(&format!("<{name}>{}</{name}>", esc(v)));
    }

    /// `<name/>`.
    pub fn empty(&mut self, name: &'static str) {
        self.line(&format!("<{name}/>"));
    }

    pub fn finish(self) -> String {
        self.out
    }
}
