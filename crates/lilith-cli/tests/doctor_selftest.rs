//! W6-03a `lilith doctor selftest`: live probes on a temp product. The database is
//! byte-identical before and after (read-only handle), the temp file is gone, and the
//! --json envelope is doctor@3. Temp dirs only.
use lilith_store::Store;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

pub fn product(t: &Path) {
    let cfg = "name = \"Nocturne\"\ndata_dir = \"data\"\n";
    std::fs::write(t.join("lilith.toml"), cfg).expect("config");
    for d in ["db", "logs", "backups", "media", "tmp"] {
        std::fs::create_dir_all(t.join("data").join(d)).expect("layout");
    }
    let s = Store::open(t.join("data/db/lilith.sqlite")).expect("db");
    s.write(|c| {
        let mk = "CREATE TABLE _migrations (plugin TEXT, version INTEGER, checksum TEXT)";
        c.execute(mk, [])?;
        c.execute("INSERT INTO _migrations VALUES ('core', 3, 'x')", [])?;
        c.execute("CREATE TABLE notes (body TEXT)", [])?;
        c.execute("INSERT INTO notes VALUES ('nocturne row data')", [])?;
        Ok(())
    })
    .expect("seed");
}

pub fn lilith(t: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .current_dir(t)
        .output()
        .expect("run lilith");
    let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code().unwrap_or(-1), v)
}

fn row<'a>(v: &'a Value, id: &str) -> &'a Value {
    let rows = v["data"]["checks"].as_array().expect("checks");
    rows.iter().find(|r| r["id"] == id).unwrap_or(&Value::Null)
}

#[test]
fn selftest_probes_live_and_leaves_the_db_byte_identical() {
    let t = tempfile::tempdir().expect("tempdir");
    product(t.path());
    let db = t.path().join("data/db/lilith.sqlite");
    settled(&db);
    let before = std::fs::read(&db).expect("db bytes");
    let (code, v) = lilith(t.path(), &["doctor", "selftest", "--json"]);
    assert!(code == 0 || code == 5, "{v}");
    assert_eq!(v["schema"], "lilith.cli/doctor@3", "{v}");
    for id in [
        "selftest.tmp_io",
        "selftest.clock",
        "selftest.db",
        "selftest.db_check",
    ] {
        assert_eq!(row(&v, id)["status"], "pass", "{id}: {v}");
    }
    assert_eq!(row(&v, "selftest.migrations")["detail"], "core@3", "{v}");
    assert!(
        row(&v, "toolchain").is_object(),
        "doctor checks run too: {v}"
    );
    assert_eq!(std::fs::read(&db).expect("db bytes"), before);
    let left = std::fs::read_dir(t.path().join("data/tmp"))
        .expect("tmp")
        .count();
    assert_eq!(left, 0, "temp file removed");
}

#[test]
fn selftest_without_db_warns_and_never_creates_it() {
    let t = tempfile::tempdir().expect("tempdir");
    std::fs::write(t.path().join("lilith.toml"), "name = \"Nocturne\"\n").expect("cfg");
    let (_, v) = lilith(t.path(), &["doctor", "selftest", "--json"]);
    assert_eq!(row(&v, "selftest.tmp_io")["status"], "warn", "{v}");
    assert_eq!(row(&v, "selftest.db")["status"], "warn", "{v}");
    assert!(
        !t.path().join("data").exists(),
        "selftest created the data dir"
    );
}

#[test]
fn selftest_bad_flag_is_usage() {
    let t = tempfile::tempdir().expect("tempdir");
    let (code, v) = lilith(t.path(), &["doctor", "selftest", "--bogus", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(v["error"]["code"], "usage", "{v}");
    assert_eq!(v["schema"], "lilith.cli/doctor@3");
}

/// Wait (<= 5 s) for the WAL to fold into the main file: the checkpoint lands when the
/// last pooled connection closes, which can trail `drop(store)` under load.
fn settled(db: &std::path::Path) {
    let wal = db.with_extension("sqlite-wal");
    for _ in 0..100 {
        if !wal.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
