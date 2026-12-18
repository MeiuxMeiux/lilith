//! schema.org JSON-LD builders (no serde_json in the sdk core: a tiny escaping writer).
//! [`Ld::missing`] names required fields that are absent, per `@type`; builders emit
//! only non-empty values, so a missing title or URL shows up there, never as `""`.

#[path = "meta_ld_build.rs"]
mod build;
pub use build::{breadcrumbs, organization, page, person, website};

/// A JSON-LD value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    Str(String),
    Num(i64),
    Obj(Ld),
    List(Vec<Val>),
}

/// One JSON-LD node: `@type` plus fields in insertion order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ld {
    ty: &'static str,
    fields: Vec<(&'static str, Val)>,
}

impl Ld {
    pub fn new(ty: &'static str) -> Self {
        Self {
            ty,
            fields: Vec::new(),
        }
    }
    /// Set `k` unless `v` is empty.
    pub fn str(self, k: &'static str, v: &str) -> Self {
        match v.is_empty() {
            true => self,
            false => self.val(k, Val::Str(v.into())),
        }
    }
    pub fn opt(self, k: &'static str, v: Option<&str>) -> Self {
        self.str(k, v.unwrap_or(""))
    }
    pub fn val(mut self, k: &'static str, v: Val) -> Self {
        self.fields.push((k, v));
        self
    }
    pub fn ty(&self) -> &'static str {
        self.ty
    }
    pub fn get(&self, k: &str) -> Option<&Val> {
        self.fields.iter().find(|(f, _)| *f == k).map(|(_, v)| v)
    }

    /// Required fields of this node (and nested nodes) that are absent.
    pub fn missing(&self) -> Vec<String> {
        let need: &[&str] = match self.ty {
            "Organization" | "WebSite" => &["name", "url"],
            "Article" => &["headline", "url", "datePublished"],
            "BreadcrumbList" => &["itemListElement"],
            "ListItem" => &["position", "name", "item"],
            "Person" => &["name"],
            _ => &["name", "url"],
        };
        let mut out: Vec<String> = need
            .iter()
            .filter(|k| self.get(k).is_none())
            .map(|k| format!("{}.{k}", self.ty))
            .collect();
        let mut walk = |v: &Val| nested(v, &mut out);
        self.fields.iter().for_each(|(_, v)| walk(v));
        out
    }

    /// The JSON text with `@context`; `<` is escaped so it can never close a script tag.
    pub fn to_json(&self) -> String {
        let mut s = String::from("{\"@context\":\"https://schema.org\",");
        self.body(&mut s);
        s
    }

    fn body(&self, s: &mut String) {
        s.push_str("\"@type\":");
        esc(s, self.ty);
        for (k, v) in &self.fields {
            s.push(',');
            esc(s, k);
            s.push(':');
            write(s, v);
        }
        s.push('}');
    }
}

fn nested(v: &Val, out: &mut Vec<String>) {
    match v {
        Val::Obj(o) => out.extend(o.missing()),
        Val::List(l) => l.iter().for_each(|x| nested(x, out)),
        _ => {}
    }
}

fn write(s: &mut String, v: &Val) {
    match v {
        Val::Str(t) => esc(s, t),
        Val::Num(n) => s.push_str(&n.to_string()),
        Val::Obj(o) => (s.push('{'), o.body(s)).1,
        Val::List(l) => {
            s.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                write(s, x);
            }
            s.push(']');
        }
    }
}

fn esc(s: &mut String, t: &str) {
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '<' => s.push_str("\\u003c"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
}
