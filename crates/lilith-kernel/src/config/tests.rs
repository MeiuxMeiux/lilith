use super::*;
use std::sync::atomic::{AtomicU32, Ordering};
const NOCTURNE: &str = r#"
name = "Nocturne"
domain = "nocturne.example"
data_dir = "data"
plugins = ["content", "community", "mail"]
skin = "nocturne"
targets = ["linux-x86_64", "linux-aarch64"]

[storage]
backend = "s3"
region = "auto"

[budgets]
art_usd = 1
mail_usd = 0.0
"#;

/// A fresh temp dir holding `lilith.toml`; removed file by file (never recursively).
struct Tmp(PathBuf);

impl Tmp {
    fn new(text: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("lilith-cfg-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("lilith.toml"), text).unwrap();
        Self(dir)
    }
    fn load(&self, env: &[(&str, &str)]) -> Result<Loaded, ConfigError> {
        let env = env
            .iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        load_with_env(&self.0.join("lilith.toml"), env.collect::<Vec<_>>())
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let data = self.0.join("data");
        for d in SUBDIRS {
            let _ = fs::remove_dir(data.join(d));
        }
        let _ = fs::remove_dir(&data);
        let _ = fs::remove_file(self.0.join("lilith.toml"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn secret_msg(r: Result<Loaded, ConfigError>) -> String {
    match r {
        Err(ConfigError::Secret(m)) => m,
        other => panic!("expected a secret refusal, got {other:?}"),
    }
}

#[test]
fn nocturne_parses_with_layout() {
    let t = Tmp::new(NOCTURNE);
    let l = t.load(&[("HOME", "/home/x"), ("EMPTY_TOKEN", "")]).unwrap();
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    let c = &l.config;
    assert_eq!((c.name.as_str(), c.slug.as_str()), ("Nocturne", "nocturne"));
    assert_eq!(c.plugins, ["content", "community", "mail"]);
    assert_eq!(c.storage.backend, "s3");
    assert_eq!(
        c.budgets,
        Budgets {
            art_usd: 1.0,
            ..Budgets::default()
        }
    );
    assert_eq!(l.data.root(), t.0.join("data"));
    assert_eq!(
        l.data.ensure().unwrap().len(),
        SUBDIRS.len() + 1,
        "root + subdirs"
    );
    assert!(
        l.data.ensure().unwrap().is_empty(),
        "second ensure makes nothing"
    );
    assert!(l.data.database().starts_with(l.data.root().join("db")));
}

#[test]
fn token_in_config_aborts_with_gui_path() {
    let t = Tmp::new(&format!("{NOCTURNE}\n[mail]\ntoken = \"pm-abc123\"\n"));
    let m = secret_msg(t.load(&[]));
    assert!(m.contains("mail.token") && m.contains(GUI_PATH), "{m}");
    assert!(!m.contains("pm-abc123"), "value must never be echoed");
    let top = secret_msg(from_str("name = \"N\"\napi_key = \"x\"\n", Path::new(".")));
    assert!(top.contains("api_key"));
}

#[test]
fn empty_secret_key_is_allowed() {
    let l = from_str("name = \"Nocturne\"\ntoken = \"\"\n", Path::new(".")).unwrap();
    assert_eq!(l.warnings.len(), 1, "unknown key still warns");
}

#[test]
fn token_env_aborts_with_gui_path() {
    let t = Tmp::new(NOCTURNE);
    let m = secret_msg(t.load(&[("NOCTURNE_TOKEN", "hunter2"), ("DB_PASSWORD", "pw")]));
    assert!(
        m.contains("NOCTURNE_TOKEN") && m.contains("DB_PASSWORD"),
        "{m}"
    );
    assert!(m.contains(GUI_PATH) && !m.contains("hunter2"), "{m}");
}

#[test]
fn unknown_keys_warn_not_crash() {
    let text =
        format!("colour = \"red\"\n{NOCTURNE}").replace("[budgets]", "[budgets]\ngpu_usd = 3");
    let l = from_str(&text, Path::new(".")).unwrap();
    assert_eq!(l.warnings.len(), 2, "{:?}", l.warnings);
    assert!(l.warnings.iter().any(|w| w.contains("`colour`")));
    assert!(l.warnings.iter().any(|w| w.contains("`budgets.gpu_usd`")));
}

#[test]
fn bad_values_fail_clearly() {
    let cases = [
        ("skin = \"x\"", "name"),
        ("name = \"Nocturne\"\nplugins = \"content\"", "plugins"),
        (
            "name = \"Nocturne\"\n[budgets]\nart_usd = -1",
            "budgets.art_usd",
        ),
        (
            "name = \"Nocturne\"\n[storage]\nbackend = \"ftp\"",
            "storage.backend",
        ),
        ("name = \"Bad Slug!\"", "slug"),
    ];
    for (text, key) in cases {
        match from_str(text, Path::new(".")) {
            Err(ConfigError::Invalid(m)) => assert!(m.contains(&format!("`{key}`")), "{m}"),
            other => panic!("{text}: {other:?}"),
        }
    }
    assert!(matches!(
        from_str("name = ", Path::new(".")),
        Err(ConfigError::Toml(_))
    ));
}
