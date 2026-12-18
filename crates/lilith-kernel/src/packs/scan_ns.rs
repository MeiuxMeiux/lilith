//! Element prefixes dropped before the tag checks: `<x:script` reads as `<script`,
//! `< / x:svg` as `</svg`, so a namespace-prefixed element cannot slip past them.
//! Attributes (`xmlns:x`) are untouched: only the name right after `<` or `</` counts.

/// `lower` with every element-name prefix removed.
pub(super) fn unprefix(lower: &str) -> String {
    let mut out = String::with_capacity(lower.len());
    let mut rest = lower;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..=at]);
        rest = rest[at + 1..].trim_start();
        if let Some(r) = rest.strip_prefix('/') {
            out.push('/');
            rest = r.trim_start();
        }
        let name = rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')))
            .unwrap_or(rest.len());
        if name > 0 && rest[name..].starts_with(':') {
            rest = &rest[name + 1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::super::scan::check;

    #[test]
    fn namespace_prefixed_elements_are_refused() {
        for b in [
            "<x:svg xmlns:x=\"http://www.w3.org/2000/svg\"><x:foreignObject/></x:svg>",
            "<svg><h:iframe/></svg>",
            "<p>a</p>< X:Script>go()</ x:script>",
        ] {
            assert!(check("files/i.svg", b.as_bytes()).is_err(), "{b}");
        }
    }
}
