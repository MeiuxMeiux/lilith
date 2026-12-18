//! A tiny deterministic JSON writer: object keys are sorted (BTreeMap), output is
//! two-space pretty-printed with a trailing newline. No serde, no feature unification risk.

use std::collections::BTreeMap;
use std::fmt::Write;

/// A JSON value with sorted object keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum J {
    Bool(bool),
    Num(u64),
    Str(String),
    Arr(Vec<J>),
    Obj(BTreeMap<&'static str, J>),
}

/// Build an object from `(key, value)` pairs; order of pairs does not matter.
pub fn obj<const N: usize>(pairs: [(&'static str, J); N]) -> J {
    J::Obj(pairs.into_iter().collect())
}

/// A string value.
pub fn s(v: impl Into<String>) -> J {
    J::Str(v.into())
}

fn esc(out: &mut String, v: &str) {
    out.push('"');
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn pad(out: &mut String, depth: usize) {
    out.push('\n');
    out.push_str(&"  ".repeat(depth));
}

fn emit(out: &mut String, v: &J, depth: usize) {
    match v {
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Num(n) => {
            let _ = write!(out, "{n}");
        }
        J::Str(t) => esc(out, t),
        J::Arr(xs) if xs.is_empty() => out.push_str("[]"),
        J::Obj(m) if m.is_empty() => out.push_str("{}"),
        J::Arr(xs) => {
            out.push('[');
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(out, depth + 1);
                emit(out, x, depth + 1);
            }
            pad(out, depth);
            out.push(']');
        }
        J::Obj(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(out, depth + 1);
                esc(out, k);
                out.push_str(": ");
                emit(out, x, depth + 1);
            }
            pad(out, depth);
            out.push('}');
        }
    }
}

/// Render `v` as pretty JSON with sorted keys and a trailing newline.
pub fn render(v: &J) -> String {
    let mut out = String::new();
    emit(&mut out, v, 0);
    out.push('\n');
    out
}
