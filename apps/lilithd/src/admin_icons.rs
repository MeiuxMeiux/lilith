//! Brand `[head]` icon links on the admin pages (DD-49), split from admin_page.rs.

/// brand.toml `[head]` icons (checked same-site paths): none = Chromium asks /favicon.ico (DD-49).
pub(super) fn icons(page: String, links: &[(String, String)]) -> String {
    let svg = |p: &str| [" type=\"image/svg+xml\"", ""][usize::from(!p.ends_with(".svg"))];
    let l = links.iter().filter(|(r, _)| r == "icon");
    let l: String = l
        .map(|(_, p)| format!("<link rel=\"icon\" href=\"{p}\"{}>", svg(p)))
        .collect();
    page.replacen("</head>", &format!("{l}</head>"), 1)
}

/// The brand.toml `[head]` links; a kernel-only build (no `content`) loads no brand: none.
pub(super) fn brand_links() -> Vec<(String, String)> {
    #[cfg(feature = "content")]
    return crate::site::brand::head::links();
    #[cfg(not(feature = "content"))]
    Vec::new()
}
