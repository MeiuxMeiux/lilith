//! REL-17: `lilith doctor prod --config <temp product>/lilith.toml --json` on temp dirs only.
//! Green instance = exit 0 with every prod row passing; each broken fact (no domain, stale
//! backup, no drill, a failed drill, placeholder updater key, secret-looking env) = exit 5
//! naming that row. Env values never reach the output; the database bytes never change.

#[path = "doctor_prod/kit.rs"]
mod kit;

use kit::{prod, product, row};

#[test]
fn green_instance_passes_and_db_is_untouched() {
    let t = tempfile::tempdir().expect("tmp");
    product(t.path(), true, 1, Some("drill_ok"));
    let db = t.path().join("data/db/lilith.sqlite");
    let before = std::fs::read(&db).expect("bytes");
    let (code, out, v) = prod(t.path(), &[]);
    assert_eq!(code, 0, "{out}");
    for id in [
        "prod.origin",
        "prod.backup",
        "prod.drill",
        "prod.audit",
        "prod.updater",
        "prod.env",
        "perms.data_dir",
    ] {
        assert_eq!(row(&v, id), "pass", "{id}: {out}");
    }
    assert_eq!(
        std::fs::read(&db).expect("bytes"),
        before,
        "doctor prod wrote to the database"
    );
}

#[test]
fn each_broken_fact_fails_its_row() {
    let cases: [(&str, bool, i64, Option<&str>); 4] = [
        ("prod.origin", false, 1, Some("drill_ok")),
        ("prod.backup", true, 27, Some("drill_ok")),
        ("prod.drill", true, 1, None),
        ("prod.drill", true, 1, Some("drill_failed")),
    ];
    for (id, domain, h, drill) in cases {
        let t = tempfile::tempdir().expect("tmp");
        product(t.path(), domain, h, drill);
        let (code, out, v) = prod(t.path(), &[]);
        assert_eq!(
            (code, row(&v, id).as_str()),
            (5, "fail"),
            "{id} {drill:?}: {out}"
        );
    }
}

#[test]
fn secret_env_is_named_never_shown() {
    let t = tempfile::tempdir().expect("tmp");
    product(t.path(), true, 1, Some("drill_ok"));
    let (code, out, v) = prod(t.path(), &[("NOCTURNE_API_KEY", "nocturne-value-7f3a")]);
    assert_eq!((code, row(&v, "prod.env").as_str()), (5, "fail"), "{out}");
    assert!(
        out.contains("NOCTURNE_API_KEY") && !out.contains("nocturne-value-7f3a"),
        "{out}"
    );
}

#[test]
fn updater_needs_a_key_or_an_off_switch() {
    let t = tempfile::tempdir().expect("tmp");
    product(t.path(), true, 1, Some("drill_ok"));
    let conf = t.path().join("apps/desktop/src-tauri");
    std::fs::create_dir_all(&conf).expect("mkdir");
    let write = |active: bool| {
        let j = format!("{{\"plugins\":{{\"updater\":{{\"active\":{active},\"pubkey\":\"PLACEHOLDER-OWNER-SETS-UPDATER-PUBLIC-KEY\"}}}}}}");
        std::fs::write(conf.join("tauri.conf.json"), j).expect("conf");
    };
    write(true);
    let (code, out, v) = prod(t.path(), &[]);
    assert_eq!(
        (code, row(&v, "prod.updater").as_str()),
        (5, "fail"),
        "{out}"
    );
    write(false);
    let (code, out, v) = prod(t.path(), &[]);
    assert_eq!(
        (code, row(&v, "prod.updater").as_str()),
        (0, "pass"),
        "{out}"
    );
}
