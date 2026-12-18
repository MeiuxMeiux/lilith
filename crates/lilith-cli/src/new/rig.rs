//! The UI test rig (DS-75, OH-09): `just ui-sweep` (browser matrix) and `just lighthouse`
//! (mobile budgets), scripts/uitest + scripts/lighthouse + ops/just/uitest.just. Every plan with
//! the site organ gets it, kit or not (the templates live with the artist kit, which proved them).
//! Product-neutral: `{{name}}` is the only fill; the binary comes from lilith.toml at run time.
use super::render::File;

macro_rules! r {
    ($p:literal) => {
        (
            $p,
            include_str!(concat!("../../../../templates/kits/artist/", $p, ".tmpl")),
        )
    };
}

/// (output path, template text) of the rig.
pub const RIG: &[(&str, &str)] = &[
    r!("ops/just/uitest.just"),
    r!("scripts/uitest/package.json"),
    r!("scripts/uitest/package-lock.json"),
    r!("scripts/uitest/fixture.sh"),
    r!("scripts/uitest/matrix.mjs"),
    r!("scripts/uitest/lib.mjs"),
    r!("scripts/uitest/probes.mjs"),
    r!("scripts/uitest/known.mjs"),
    r!("scripts/uitest/flows/README.md"),
    r!("scripts/lighthouse/run.sh"),
    r!("scripts/lighthouse/lh.mjs"),
    r!("scripts/lighthouse/budget.mjs"),
    r!("scripts/lighthouse/budget.json"),
    r!("scripts/lighthouse/proxy.mjs"),
];

/// Add the rig when the plan has a site; a file already in `files` (a kit's) is left alone.
pub fn layer(name: &str, organs: &[String], files: &mut Vec<File>) {
    if !organs.iter().any(|o| o == "site") {
        return;
    }
    for (path, t) in RIG {
        if files.iter().any(|f| f.path == *path) {
            continue;
        }
        files.push(File {
            path,
            text: t.replace("{{name}}", name),
            exec: path.ends_with(".sh"),
        });
    }
}
