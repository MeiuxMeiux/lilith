//! Content checks: a file's type comes from its bytes, never its extension alone. An image
//! or font magic passes only under a matching extension (else the text check runs, so a
//! polyglot `x.html` = `GIF89a<script>` is refused); executables, scripts, event handlers and script URLs are
//! refused; text must be UTF-8; SVG is refused if it can run or fetch anything, other text
//! if it fetches from another origin (`src`, `<link href>`, CSS `url()`/`@import`). CSS
//! checks also run on the text with CSS backslash escapes decoded (`\75 rl(` = `url(`).

use super::scan_html::{css_unescape, decode, has_handler, squash};
use super::scan_ref::external_ref;
use super::Reject;

/// Media magic and the extensions it may carry.
const MEDIA: &[(&[u8], &[&str])] = &[
    (b"\x89PNG\r\n\x1a\n", &[".png"]),
    (b"\xff\xd8\xff", &[".jpg", ".jpeg"]),
    (b"GIF87a", &[".gif"]),
    (b"GIF89a", &[".gif"]),
    (b"wOF2", &[".woff2"]),
    (b"wOFF", &[".woff"]),
];
const EXEC: &[&[u8]] = &[
    b"\x7fELF",
    b"MZ",
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
    b"\xca\xfe\xba\xbe",
    b"\0asm",
    b"dex\n",
];
/// Line openers that only code has (case-sensitive). Applied to every text file.
const JS_LINES: &[&str] = &[
    "function ",
    "function(",
    "async function",
    "(function",
    "!function",
    "var ",
    "let ",
    "const ",
    "import ",
    "export ",
    "require(",
    "module.exports",
    "document.",
    "window.",
    "eval(",
    "globalThis.",
    "self.addEventListener",
    "\"use strict\"",
    "'use strict'",
];
const CSS_CODE: &[&str] = &["expression(", "-moz-binding", "behavior:", "<script"];
const SVG_BAD: &[&str] = &[
    "<foreignobject",
    "<!entity",
    "<!doctype",
    "<iframe",
    "<embed",
    "<object",
];
const SCRIPT_URLS: &[&str] = &["javascript:", "vbscript:", "livescript:", "data:text/html"];
const BAD_EXT: &[&str] = &[
    ".js", ".mjs", ".cjs", ".wasm", ".exe", ".sh", ".bat", ".ps1", ".py",
];

fn script(path: &str, why: &str) -> Reject {
    Reject::Script {
        path: path.into(),
        why: why.into(),
    }
}

/// Check one payload file; `Ok(())` if it is inert data.
pub fn check(path: &str, bytes: &[u8]) -> Result<(), Reject> {
    if EXEC.iter().any(|m| bytes.starts_with(m)) {
        return Err(script(path, "executable"));
    }
    let lower_path = path.to_ascii_lowercase();
    if BAD_EXT.iter().any(|e| lower_path.ends_with(e)) {
        return Err(script(path, "script extension"));
    }
    if media(&lower_path, bytes) {
        return Ok(());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Reject::UnknownType(path.into()))?;
    let lower = super::scan_ns::unprefix(&text.to_ascii_lowercase());
    text_check(path, text, &lower)
}

/// True only when the bytes carry a media magic AND the name has its extension.
fn media(lower_path: &str, bytes: &[u8]) -> bool {
    let webp = bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    if webp && lower_path.ends_with(".webp") {
        return true;
    }
    MEDIA
        .iter()
        .any(|(m, exts)| bytes.starts_with(m) && exts.iter().any(|e| lower_path.ends_with(e)))
}

fn text_check(path: &str, orig: &str, t: &str) -> Result<(), Reject> {
    if t.trim_start_matches('\u{feff}').starts_with("#!") {
        return Err(script(path, "shebang"));
    }
    // CSS escapes (after entities, as in a style attribute) decoded for the CSS checks.
    let css = css_unescape(&decode(t)).to_ascii_lowercase();
    if let Some(c) = CSS_CODE.iter().find(|c| t.contains(*c) || css.contains(*c)) {
        return Err(script(path, c));
    }
    for line in orig.lines().map(str::trim_start) {
        if let Some(j) = JS_LINES.iter().find(|j| line.starts_with(*j)) {
            return Err(script(path, j.trim()));
        }
    }
    let squashed = squash(t);
    if SCRIPT_URLS.iter().any(|u| squashed.contains(u)) {
        return Err(Reject::ScriptUrl(path.into()));
    }
    if has_handler(t) {
        return Err(Reject::EventHandler(path.into()));
    }
    if t.contains("<svg") {
        if let Some(b) = SVG_BAD.iter().find(|b| t.contains(*b)) {
            return Err(Reject::Svg {
                path: path.into(),
                why: b.trim_start_matches('<').into(),
            });
        }
        if external_ref(t, true) || external_ref(&css, true) {
            return Err(Reject::Svg {
                path: path.into(),
                why: "external reference".into(),
            });
        }
    } else if external_ref(t, false) || external_ref(&css, false) {
        return Err(script(path, "external reference"));
    }
    Ok(())
}
