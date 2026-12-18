//! DS-99: islands are served minified: comments and indentation go, line breaks, strings,
//! template text and regex literals stay. `LILITH_MINIFY_OUT=<dir>` writes every served
//! module (source + minified) there for the acorn token-equality check.
use lilithd::site::islands::{self, minify_js};

#[test]
fn comments_and_indent_go_literals_stay() {
    let js = "// head\nexport function f(a) {\n  /* why */ const s = '// not';\n  \
              const r = /[/*]+\\//g; // tail\n\n  return `x ${ a + `y` }  // z` / 2;\n}\n";
    assert_eq!(
        minify_js(js),
        "export function f(a){\nconst s='// not';\nconst r=/[/*]+\\//g;\n\
         return`x ${a+`y`}  // z`/2;\n}\n"
    );
}

#[test]
fn needed_spaces_stay() {
    assert_eq!(
        minify_js("a + +b; c - -d; return x"),
        "a+ +b;c- -d;return x"
    );
    assert_eq!(minify_js("x = a / b / c"), "x=a/b/c");
    assert_eq!(minify_js("if (x) /re/.test(y)"), "if(x)/re/.test(y)");
}

#[test]
fn every_module_is_served_smaller() {
    let (mut raw, mut min) = (0, 0);
    let out = std::env::var_os("LILITH_MINIFY_OUT").map(std::path::PathBuf::from);
    for ((path, src), served) in islands::MODULES.iter().zip(islands::served()) {
        assert!(served.len() <= src.len(), "{path}");
        assert_eq!(
            *served,
            minify_js(src),
            "{path}: build.rs = runtime minifier (DS-100)"
        );
        (raw, min) = (raw + src.len(), min + served.len());
        if let Some(dir) = &out {
            let f = dir.join(path.replace('/', "__"));
            std::fs::write(f.with_extension("src.js"), src).unwrap();
            std::fs::write(f.with_extension("min.js"), served).unwrap();
        }
    }
    assert!(min * 100 < raw * 85, "{min} of {raw} bytes");
    if let Some(dir) = &out {
        let src = include_str!("../../../ui/site-islands/islands.js");
        let src = src.replace("__V__", &islands::version());
        std::fs::write(dir.join("loader.src.js"), src).unwrap();
        std::fs::write(dir.join("loader.min.js"), islands::loader().2).unwrap();
    }
}

/// DS-100: build.rs's version and loader are the bytes DS-99 computed at runtime.
#[test]
fn build_time_version_and_loader_match_the_runtime_recipe() {
    use sha2::{Digest, Sha256};
    let mut all = Vec::new();
    for (p, s) in islands::MODULES {
        for part in [p.as_bytes(), s.as_bytes()] {
            all.extend_from_slice(part);
            all.push(0);
        }
    }
    let v: String = Sha256::digest(&all)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(islands::version(), v[..16]);
    let src = include_str!("../../../ui/site-islands/islands.js").replace("__V__", &v[..16]);
    assert_eq!(islands::loader().2, minify_js(&src).into_bytes());
    let paths: Vec<&str> = islands::MODULES.iter().map(|(p, _)| *p).collect();
    assert_eq!(islands::built::PATHS, &paths[..]);
}
