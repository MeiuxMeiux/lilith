//! DS-100: minify the base sheet (`site.css` + `nav.css` + `quote.css`, as `BASE_CSS`) at build
//! time so the binary embeds only the minified text; `render::base_css()` includes the result.
//! BETA-CUT follow-up: `portal.css` is its own sheet (`portal.min.css`), linked only on pages that
//! mount a member portal island, under a content-hashed name (`portal.href`).

#[path = "src/render/minify_css.rs"]
mod minify_css;

const BASE: [&str; 3] = ["site.css", "nav.css", "quote.css"];

/// FNV-1a 64: a stable content hash for the portal sheet's URL (no build-dependency needed).
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn main() {
    let dir = "src/render";
    for f in BASE.iter().chain(&["portal.css", "minify_css.rs"]) {
        println!("cargo:rerun-if-changed={dir}/{f}");
    }
    let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).expect("sheet source");
    let css: String = BASE.iter().map(|f| read(f)).collect();
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let min = minify_css::minify_css(&css);
    std::fs::write(format!("{out}/base.min.css"), min).expect("write base.min.css");
    let portal = minify_css::minify_css(&read("portal.css"));
    let href = format!("/assets/portal.{:016x}.css", fnv(portal.as_bytes()));
    std::fs::write(format!("{out}/portal.min.css"), portal).expect("write portal.min.css");
    std::fs::write(format!("{out}/portal.href"), href).expect("write portal.href");
}
