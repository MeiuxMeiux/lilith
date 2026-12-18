// The command list and the brand pack, both through meiux-shell's std-only build
// halves (included by #[path], so tauri never enters the build dependencies).
#[path = "../../../vendor/meiux-shell/src/brand.rs"]
#[allow(dead_code)]
mod brand;
#[path = "../../../vendor/meiux-shell/src/build.rs"]
#[allow(dead_code)]
mod shell_build;

use std::path::PathBuf;

// A bad brand/brand.json, or a tauri.conf.json that drifts from it, is a build error;
// src/app_id.rs includes the generated PRODUCT/TITLE/HOST_BG.
fn brand_pack(conf_dir: &std::path::Path) {
    let pack_dir = conf_dir.join("../brand");
    println!("cargo:rerun-if-changed={}", pack_dir.display());
    println!("cargo:rerun-if-changed=tauri.conf.json");
    let pack = brand::BrandPack::load(&pack_dir).unwrap_or_else(|e| panic!("{e}"));
    let conf =
        std::fs::read_to_string(conf_dir.join("tauri.conf.json")).expect("read tauri.conf.json");
    let conf: serde_json::Value = serde_json::from_str(&conf).expect("parse tauri.conf.json");
    if let Err(why) = brand::check_tauri_conf(&pack, &conf, &pack_dir, conf_dir) {
        panic!("{why}");
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("brand.rs");
    std::fs::write(out, pack.rust_consts()).expect("write brand.rs");
}

fn main() {
    let conf_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    brand_pack(&conf_dir);
    println!("cargo:rerun-if-env-changed=LILITH_BUILD_KIND");
    // The app's own commands: lib.rs `app_commands!` registers the same names
    // (support_bundle and save_diagnostics only while SERVICES.support is Some); a crate test fails
    // when this list and lib.rs disagree.
    let commands = Box::leak(
        shell_build::commands(&["support_bundle", "save_diagnostics"]).into_boxed_slice(),
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("commands.rs");
    std::fs::write(
        out,
        format!("pub const COMMANDS: &[&str] = &{commands:?};\n"),
    )
    .expect("write commands.rs");
    // A grant for a command that is not registered is a build error, never a silent no-op.
    if let Err(why) = shell_build::check(std::path::Path::new("capabilities"), commands) {
        panic!("{why}");
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("tauri-build failed");
}
