//! The organ manifest (W1-40): every piece a product can have, as fixed template rows.
//! A product is the core files plus a set of organs; `lilith new --profile` picks a set
//! and `lilith add <organ>` grows it. Paths are literals: no input reaches them.

/// (output path, template, executable)
pub type Tmpl = (&'static str, &'static str, bool);

macro_rules! tmpl {
    ($p:literal) => {
        include_str!(concat!("../../../../templates/product/", $p, ".tmpl"))
    };
}
macro_rules! f {
    ($p:literal) => {
        ($p, tmpl!($p), false)
    };
}

/// Written for every product, whatever its organs.
pub const CORE: &[Tmpl] = &[
    f!("lilith.toml"),
    f!("justfile"),
    f!("Cargo.toml"),
    f!("rust-toolchain.toml"),
    (".gitignore", tmpl!("gitignore"), false),
    f!("README.md"),
    f!("AGENTS.md"),
];
/// Written last so the file order of older scaffolds is kept.
pub const TAIL: &[Tmpl] = &[("scripts/check.sh", tmpl!("scripts/check.sh"), true)];

/// One addable piece.
#[derive(Debug)]
pub struct Organ {
    pub id: &'static str,
    pub summary: &'static str,
    /// Organs pulled in with this one.
    pub needs: &'static [&'static str],
    /// Cargo workspace member this organ adds, if any.
    pub member: Option<&'static str>,
    pub files: &'static [Tmpl],
}

const fn o(
    id: &'static str,
    summary: &'static str,
    needs: &'static [&'static str],
    member: Option<&'static str>,
    files: &'static [Tmpl],
) -> Organ {
    Organ {
        id,
        summary,
        needs,
        member,
        files,
    }
}

/// Every organ, in render order. Organ ids never equal a plugin id (`lilith add` takes
/// both). This order is the file order of a scaffold.
#[rustfmt::skip]
pub const ORGANS: &[Organ] = &[
    o("cli", "std-only command line binary", &[], Some("apps/cli"),
        &[f!("apps/cli/Cargo.toml"), f!("apps/cli/src/main.rs")]),
    o("daemon", "long-running worker, no HTTP", &["ops"], Some("apps/daemon"),
        &[f!("apps/daemon/Cargo.toml"), f!("apps/daemon/src/main.rs")]),
    o("server", "HTTP server; plugins are its cargo features", &["ops"], Some("apps/server"),
        &[f!("apps/server/Cargo.toml"), f!("apps/server/src/main.rs"), f!("apps/server/src/load.rs"),
          f!("ops/just/server.just"),
          f!("ops/systemd/server.service"), f!("ops/nginx/site.conf")]),
    o("site", "public site pages + mail templates", &["server", "brand"], None,
        &[f!("site/pages/home.toml"), f!("mail/welcome.md")]),
    o("brand", "brand and style guide", &[], None, &[f!("brand/brand.toml")]),
    o("ops", "deploy kit (instructions, not actions)", &[], None, &[f!("ops/README.md")]),
    o("desktop", "Tauri 2 app in its own workspace", &["brand"], None, &[
        f!("apps/desktop/README.md"),
        f!("apps/desktop/src-tauri/Cargo.toml"),
        f!("apps/desktop/src-tauri/build.rs"),
        f!("apps/desktop/src-tauri/src/main.rs"),
        f!("apps/desktop/src-tauri/tauri.conf.json"),
        f!("apps/desktop/src-tauri/capabilities/main.json"),
        f!("apps/desktop/web/index.html"),
    ]),
    o("hermes", "signed update channels + release recipe", &[], None,
        &[f!("ops/hermes.toml"), f!("ops/just/hermes.just")]),
    o("noah", "backup recipe (new file, never replaces)", &[], None, &[f!("ops/just/noah.just")]),
    o("tiamat", "fail-closed pre-commit gate", &[], None,
        &[(".githooks/pre-commit", tmpl!("githooks/pre-commit"), true), f!("ops/just/tiamat.just")]),
    o("bael", "runtime guardian for heavy recipes", &[], None,
        &[f!("ops/bael.toml"), f!("ops/just/bael.just")]),
    o("thoth", "picture guides: guide lint, Help bundle, demo data for shots", &[], None, &[
        f!("docs/guide/01-start.md"),
        f!("docs/guide/shots/start.svg"),
        f!("ops/demo.toml"),
        f!("ops/just/thoth.just"),
    ]),
    o("leviathan", "ask-lev-first note + registration", &[], None, &[f!("notes/leviathan.md")]),
    o("jiva", "hive-ready: CLAUDE.md, cards, handoffs, plans, recipes (no Jiva code)", &[], None, &[
        f!("docs/CARDS.md"), f!("CLAUDE.md"), f!("docs/HANDOFF.md"), f!("docs/plans/README.md"),
        f!("ops/just/jiva.just"),
    ]),
    o("argus", "web doctor: static page checks + mobile Lighthouse gate", &[], None,
        &[f!("ops/just/argus.just")]),
];

pub fn get(id: &str) -> Option<&'static Organ> {
    ORGANS.iter().find(|o| o.id == id)
}

pub fn ids() -> Vec<&'static str> {
    ORGANS.iter().map(|o| o.id).collect()
}

/// `want` plus everything it needs, in ORGANS order. Unknown ids are an error.
pub fn resolve(want: &[String]) -> Result<Vec<&'static Organ>, String> {
    let mut on: Vec<&str> = Vec::new();
    let mut stack: Vec<&str> = want.iter().map(String::as_str).collect();
    while let Some(id) = stack.pop() {
        let organ = get(id).ok_or(format!("unknown organ {id:?}; known: {}", ids().join(", ")))?;
        if !on.contains(&organ.id) {
            on.push(organ.id);
            stack.extend(organ.needs);
        }
    }
    Ok(ORGANS.iter().filter(|o| on.contains(&o.id)).collect())
}

/// The `case` arms of the product's scripts/check.sh: each organ's required files.
pub fn check_arms() -> String {
    ORGANS
        .iter()
        .map(|o| {
            let files: Vec<&str> = o.files.iter().map(|f| f.0).collect();
            format!("    {}) need {} ;;\n", o.id, files.join(" "))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn organ_ids_never_shadow_plugins() {
        for o in super::ORGANS {
            assert!(!crate::new::plugins::known(o.id), "{}", o.id);
            assert!(o.needs.iter().all(|n| super::get(n).is_some()), "{}", o.id);
        }
    }
}
