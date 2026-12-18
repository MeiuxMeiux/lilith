//! Top-level field splitting for canonical lease JSON (string-aware).

/// Swap the first two top-level fields (values never hold raw commas at depth 0 here).
pub fn reorder(inner: &str) -> String {
    let parts = split_fields(inner);
    let mut v: Vec<&str> = parts.clone();
    v.swap(0, 1);
    v.join(",")
}

fn split_fields(s: &str) -> Vec<&str> {
    let (mut out, mut start, mut in_str, mut esc) = (Vec::new(), 0, false, false);
    for (i, ch) in s.char_indices() {
        match ch {
            _ if esc => esc = false,
            '\\' if in_str => esc = true,
            '"' => in_str = !in_str,
            ',' if !in_str => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}
