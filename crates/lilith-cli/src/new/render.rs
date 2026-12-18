//! The product scaffold (PLAN section 4): templates/product/ embedded at build time and
//! filled by plain substitution of known `{{key}}`s. No template engine, no shell. Which
//! files are written follows the organ set (new/organs.rs, W1-40).

use super::libs;
use super::opts::Opts;
use super::organs::{self, Tmpl, CORE, ORGANS, TAIL};

/// One rendered file.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub path: &'static str,
    pub text: String,
    pub exec: bool,
}

/// "nocturne-shop" -> "Nocturne Shop"
pub fn title(name: &str) -> String {
    let cap = |w: &str| {
        let mut c = w.chars();
        c.next()
            .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
            .unwrap_or_default()
    };
    name.split('-').map(cap).collect::<Vec<_>>().join(" ")
}

fn quoted(v: &[String]) -> String {
    v.iter()
        .map(|s| format!("{s:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn plugins_rs(p: &[String]) -> String {
    if p.is_empty() {
        return "&[]".into();
    }
    let item = |id: &String| format!("({id:?}, cfg!(feature = {id:?}))");
    let line = format!("&[{}]", p.iter().map(item).collect::<Vec<_>>().join(", "));
    // rustfmt keeps the const on one line when it fits in 100 columns
    if "const PLUGINS: &[(&str, bool)] = ;".len() + line.len() <= 100 {
        return line;
    }
    let rows: String = p
        .iter()
        .map(|id| format!("    ({id:?}, cfg!(feature = {id:?})),\n"))
        .collect();
    format!("&[\n{rows}]")
}

fn vars(o: &Opts) -> Vec<(&'static str, String)> {
    let or_none = |v: &[String]| match v.is_empty() {
        true => "none".to_string(),
        false => v.join(", "),
    };
    let members: Vec<String> = ORGANS
        .iter()
        .filter(|g| o.organs.iter().any(|id| id == g.id))
        .filter_map(|g| g.member.map(String::from))
        .collect();
    vec![
        ("{{name}}", o.name.clone()),
        ("{{title}}", title(&o.name)),
        ("{{domain}}", o.domain.clone()),
        ("{{skin}}", o.skin.clone()),
        ("{{plugins_toml}}", quoted(&o.plugins)),
        ("{{targets_toml}}", quoted(&o.targets)),
        ("{{plugins_list}}", or_none(&o.plugins)),
        ("{{targets_list}}", o.targets.join(", ")),
        ("{{plugins_rs}}", plugins_rs(&o.plugins)),
        (
            "{{features_toml}}",
            o.plugins
                .iter()
                .map(|p| super::plugins::feature_line(p))
                .collect(),
        ),
        ("{{profile}}", o.profile.clone()),
        ("{{organs_toml}}", quoted(&o.organs)),
        ("{{organs_list}}", or_none(&o.organs)),
        ("{{members_toml}}", quoted(&members)),
        ("{{organ_checks}}", organs::check_arms()),
        ("{{libs_cli}}", libs_block(o, "cli")),
        ("{{libs_daemon}}", libs_block(o, "daemon")),
        ("{{libs_server}}", libs_block(o, "server")),
    ]
}

/// The live lilith deps of crate organ `id`, as its Cargo.toml (in its member dir) sees them.
fn libs_block(o: &Opts, id: &str) -> String {
    let member = ORGANS.iter().find(|g| g.id == id).and_then(|g| g.member);
    let crate_dir = libs::absolute(&o.dir).join(member.unwrap_or("."));
    libs::block(id, &crate_dir, &o.lilith).unwrap_or_default()
}

fn fill_all<'a>(o: &Opts, rows: impl Iterator<Item = &'a Tmpl>) -> Vec<File> {
    let vars = vars(o);
    let mut out: Vec<File> = Vec::new();
    for (path, t, exec) in rows {
        if out.iter().any(|f| f.path == *path) {
            continue;
        }
        let text = vars.iter().fold(t.to_string(), |s, (k, v)| s.replace(k, v));
        out.push(File {
            path,
            text,
            exec: *exec,
        });
    }
    out
}

fn organ_rows<'a>(ids: &'a [String]) -> impl Iterator<Item = &'static Tmpl> + 'a {
    ORGANS
        .iter()
        .filter(move |g| ids.iter().any(|id| id == g.id))
        .flat_map(|g| g.files.iter())
}

/// Every file of the scaffold for validated `o`, in a fixed order.
pub fn render(o: &Opts) -> Vec<File> {
    fill_all(o, CORE.iter().chain(organ_rows(&o.organs)).chain(TAIL))
}

/// Only the files of organs `ids` (for `lilith add <organ>`), filled from `o`.
pub fn organ_files(o: &Opts, ids: &[String]) -> Vec<File> {
    fill_all(o, organ_rows(ids))
}
