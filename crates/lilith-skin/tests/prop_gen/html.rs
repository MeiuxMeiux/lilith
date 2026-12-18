//! Output checker: a strict tokenizer for the renderer's HTML subset. Text holds no raw
//! `<>"'` and only known entities; tags and attributes are allowlisted; no `on*`/style;
//! every href/src/action passes the URL guard; tags balance.
use super::urls::url_attr;

#[rustfmt::skip]
const TAGS: &[&str] = &[
    "p", "a", "span", "strong", "em", "u", "s", "code", "pre", "iframe", "div", "img", "section",
    "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "footer", "ul", "ol", "li", "nav",
    "li-textfx", "form", "input", "label", "textarea", "fieldset", "legend", "button",
];
#[rustfmt::skip]
const ATTRS: &[&str] = &[
    "href", "rel", "class", "data-lang", "data-island", "src", "title", "loading", "sandbox",
    "referrerpolicy", "allow", "alt", "aria-label", "aria-hidden", "effect", "seed", "method",
    "enctype", "action", "type", "name", "value", "required", "maxlength", "rows", "accept",
    "multiple", "tabindex", "autocomplete", "data-reveal",
];
const VOID: &[&str] = &["img", "input"];
const ENTS: &[&str] = &["&amp;", "&lt;", "&gt;", "&quot;", "&#x27;"];

pub fn unesc(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

fn ents_ok(s: &str) -> Result<(), String> {
    match s
        .match_indices('&')
        .find(|(i, _)| !ENTS.iter().any(|e| s[*i..].starts_with(e)))
    {
        Some((i, _)) => Err(format!("bare & at {:?}", &s[i..s.len().min(i + 12)])),
        None => Ok(()),
    }
}

/// Check one rendered fragment; `hosts` are the embed hosts it was rendered with.
pub fn check(html: &str, hosts: &[&str]) -> Result<(), String> {
    if html.to_ascii_lowercase().contains("<script") {
        return Err("<script in output".into());
    }
    let (mut rest, mut stack) = (html, Vec::<&str>::new());
    loop {
        let i = rest.find('<').unwrap_or(rest.len());
        let txt = &rest[..i];
        if let Some(c) = txt.chars().find(|c| matches!(c, '>' | '"' | '\'')) {
            return Err(format!("raw {c:?} in text {txt:?}"));
        }
        ents_ok(txt)?;
        if i == rest.len() {
            break;
        }
        let end = rest[i..].find('>').ok_or("unclosed tag")? + i;
        let body = &rest[i + 1..end];
        rest = &rest[end + 1..];
        if let Some(name) = body.strip_prefix('/') {
            if stack.pop() != Some(name) {
                return Err(format!("unbalanced </{name}>"));
            }
            continue;
        }
        let (tag, mut at) = body.split_once(' ').unwrap_or((body, ""));
        if !TAGS.contains(&tag) {
            return Err(format!("tag {tag:?}"));
        }
        while !at.is_empty() {
            let n = at.find([' ', '=']).unwrap_or(at.len());
            let a = &at[..n];
            if !ATTRS.contains(&a) || a.starts_with("on") || a == "style" {
                return Err(format!("attr {a:?} on {tag}"));
            }
            at = &at[n..];
            if let Some(after) = at.strip_prefix("=\"") {
                let (v, after) = after.split_once('"').ok_or("unquoted value")?;
                if v.contains(['<', '>', '\'']) {
                    return Err(format!("raw markup in {a}={v:?}"));
                }
                ents_ok(v)?;
                if matches!(a, "href" | "src" | "action") {
                    url_attr(tag, a, &unesc(v), hosts)?;
                }
                at = after;
            }
            at = at.strip_prefix(' ').unwrap_or(at);
        }
        if !VOID.contains(&tag) {
            stack.push(tag);
        }
    }
    stack
        .is_empty()
        .then_some(())
        .ok_or_else(|| format!("unclosed {stack:?}"))
}
