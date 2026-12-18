//! DS-100: minify the islands at build time so the binary embeds only the minified text.
//! The module list is the `m!("...")` rows of `src/site/islands.rs` (one list); emits
//! `islands_gen.rs` with PATHS, SERVED (minified, same order), VERSION (hash over the
//! original paths + sources, as before) and LOADER (minified, version filled in).

#[path = "src/site/minify_js.rs"]
mod minify_js;
use minify_js::minify_js;
use sha2::{Digest, Sha256};
use std::fmt::Write;

fn read(p: &str) -> String {
    println!("cargo:rerun-if-changed={p}");
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn main() {
    println!("cargo:rerun-if-changed=src/site/minify_js.rs");
    let list = read("src/site/islands.rs");
    let paths: Vec<&str> = list
        .split("m!(\"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .collect();
    let (mut all, mut code) = (Vec::new(), String::from("pub const PATHS: &[&str] = &[\n"));
    let mut served = String::from("pub const SERVED: &[&str] = &[\n");
    for p in &paths {
        let src = read(&format!("../../ui/{p}"));
        for part in [p.as_bytes(), src.as_bytes()] {
            all.extend_from_slice(part);
            all.push(0);
        }
        writeln!(code, "    {p:?},").unwrap();
        writeln!(served, "    {:?},", minify_js(&src)).unwrap();
    }
    let v: String = Sha256::digest(&all)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let v = &v[..16];
    let loader = minify_js(&read("../../ui/site-islands/islands.js").replace("__V__", v));
    writeln!(code, "];\n{served}];\npub const VERSION: &str = {v:?};").unwrap();
    writeln!(code, "pub const LOADER: &str = {loader:?};").unwrap();
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    std::fs::write(format!("{out}/islands_gen.rs"), code).expect("write islands_gen.rs");
}
