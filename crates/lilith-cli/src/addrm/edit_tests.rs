//! Unit tests for the pure edits in `edit.rs`.
use super::edit::*;

const LT: &str = "# keep me\n[product]\nname = \"nocturne\"\nplugins = [\"mail\"] # trailing\n";
const CT: &str =
    "[features]\n# one per plugin\ndefault = [\"mail\"]\nmail = []\n\n[lints]\nworkspace = true\n";

#[test]
fn manifest_keeps_comments_and_is_idempotent() {
    let a = manifest(LT, "content", true).expect("add");
    assert!(
        a.starts_with("# keep me\n") && a.contains("# trailing"),
        "{a}"
    );
    assert!(a.contains("plugins = [\"mail\", \"content\"]"), "{a}");
    assert_eq!(manifest(&a, "content", true).expect("again"), a);
    assert_eq!(manifest(&a, "content", false).expect("rm"), LT);
    assert!(manifest("[product]\n", "mail", true).is_err());
    assert!(manifest("[product\n", "mail", true).is_err());
}

#[test]
fn features_add_and_drop() {
    let (a, on) = features(CT, "content", true).expect("add");
    assert_eq!(on, ["mail", "content"]);
    assert!(
        a.contains("content = [\"lilithd/content\"]") && a.contains("# one per plugin"),
        "{a}"
    );
    let (r, on) = features(&a, "mail", false).expect("rm");
    assert_eq!(on, ["content"]);
    assert!(
        !r.contains("mail") && r.contains("default = [\"content\"]"),
        "{r}"
    );
}

#[test]
fn main_rs_rewrites_only_the_const() {
    let m = "a\nconst PLUGINS: &[(&str, bool)] = &[];\nfn x() {}\n";
    let got = main_rs(m, &["mail".into()]).expect("shape");
    assert!(
        got.contains("= &[(\"mail\", cfg!(feature = \"mail\"))];\nfn x"),
        "{got}"
    );
    assert_eq!(main_rs(&got, &[]).as_deref(), Some(m));
    assert_eq!(main_rs("fn main() {}", &[]), None);
}

#[test]
fn server_dir_must_be_relative() {
    assert_eq!(
        rel_path("", "server", "apps/server").expect("dflt"),
        "apps/server"
    );
    assert!(rel_path("[paths]\nserver = \"../x\"\n", "server", "s").is_err());
    assert!(rel_path("[paths]\nserver = \"/x\"\n", "server", "s").is_err());
}
