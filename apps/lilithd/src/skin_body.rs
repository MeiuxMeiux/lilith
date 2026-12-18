//! OH-31: the cached page carries the configured skin's `<body data-li-*>` layout; per
//! request the body tag is swapped for the worn skin's (a plain pack gets plain `<body>`).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// `html` with its first `<body>` tag set to pack `skin`'s layout. A body tag carrying
/// anything but the layout attributes is left alone.
pub fn wear(mut html: String, skin: &str) -> String {
    let Some(i) = html.find("<body") else {
        return html;
    };
    let Some(n) = html[i..].find('>').map(|n| n + 1) else {
        return html;
    };
    let tag = &html[i..i + n];
    if tag == "<body>" || tag.starts_with("<body data-li-header=") {
        html.replace_range(i..i + n, &tag_for(skin));
    }
    html
}

/// Pack `id`'s `<body ...>` tag, memoised per known pack; anything else is plain `<body>`.
fn tag_for(id: &str) -> String {
    static MEMO: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let memo = MEMO.get_or_init(Default::default);
    if let Some(t) = memo.lock().ok().and_then(|m| m.get(id).cloned()) {
        return t;
    }
    if !crate::skin::known(id) {
        return "<body>".into();
    }
    let page = crate::skin::fonts()
        .map(|f| crate::skin::page(id, &f))
        .unwrap_or_default();
    let tag = page
        .find("<body")
        .and_then(|i| Some(page[i..=i + page[i..].find('>')?].to_string()))
        .unwrap_or_else(|| "<body>".into());
    if let Ok(mut m) = memo.lock() {
        m.insert(id.to_string(), tag.clone());
    }
    tag
}
