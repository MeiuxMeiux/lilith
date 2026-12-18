//! W7-04a block checks for PUT blocks: each block must lower (1:1, content's own lowering)
//! to a skin block that is not the placeholder, at any column depth; else 422
//! `{error: "bad_block", index, reason}` with `reason` = `malformed` (unknown kind or
//! bad shape) | `unrenderable` (parses, but the skin refuses it: caps, depth).

use lilith_plugin_content::blocks::{lower_all, ContentBlock, RenderCfg, SkinBlock, PLACEHOLDER};
use serde_json::Value;

/// True when `b` or any block nested in it is the placeholder.
fn has_placeholder(b: &SkinBlock) -> bool {
    match b {
        SkinBlock::Paragraph { text } => text == PLACEHOLDER,
        SkinBlock::Columns { columns } => columns.iter().flatten().any(has_placeholder),
        _ => false,
    }
}

/// The first block that would render as the placeholder: `(index, reason)`.
pub(super) fn first_bad(blocks: &[Value], cfg: &RenderCfg) -> Option<(usize, &'static str)> {
    let lowered = lower_all(blocks, cfg);
    lowered
        .iter()
        .zip(blocks)
        .enumerate()
        .find_map(|(i, (s, raw))| {
            let reason = match ContentBlock::parse(raw) {
                None => "malformed",
                Some(_) if has_placeholder(s) => "unrenderable",
                Some(_) => return None,
            };
            Some((i, reason))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_first_bad_block() {
        let cfg = RenderCfg::default();
        let good = json!({"kind": "heading", "level": 2, "text": "Hi"});
        assert_eq!(first_bad(std::slice::from_ref(&good), &cfg), None);
        let unknown = json!({"kind": "marquee"});
        assert_eq!(
            first_bad(&[good.clone(), unknown], &cfg),
            Some((1, "malformed"))
        );
        let nested = json!({"kind": "columns", "columns": [[good.clone()], [{"kind": "x"}]]});
        assert_eq!(first_bad(&[nested], &cfg), Some((0, "unrenderable")));
    }
}
