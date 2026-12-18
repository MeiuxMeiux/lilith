//! The generated app's own checks: names agree with tauri.conf.json and the brand
//! pack, log + support are on and redacted (support_bundle registered and
//! granted), and the stub Core answers health and nothing else.

use std::io::{Read, Write};
use std::path::Path;

use meiux_shell::CoreWiring;

use crate::app_id::{ID, WINDOW};
use crate::core_stub::{route, StubCore};

fn conf() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn identifier_and_product_are_tauri_confs() {
    let conf = conf();
    assert_eq!(conf["identifier"].as_str(), Some(ID.identifier));
    assert_eq!(conf["productName"].as_str(), Some(ID.product));
    assert_eq!(ID.keychain_service, ID.identifier);
}

#[test]
fn csp_is_locked_down() {
    let conf = conf();
    let csp = conf["app"]["security"]["csp"].as_str().unwrap();
    assert!(!csp.contains("unsafe-"), "{csp}");
    for d in [
        "object-src 'none'",
        "base-uri 'none'",
        "frame-ancestors 'none'",
    ] {
        assert!(csp.contains(d), "missing {d}: {csp}");
    }
}

#[test]
fn brand_pack_drives_the_window_and_bundle() {
    let conf_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pack_dir = conf_dir.join("../brand");
    let pack = meiux_shell::brand::BrandPack::load(&pack_dir).unwrap();
    meiux_shell::brand::check_tauri_conf(&pack, &conf(), &pack_dir, conf_dir).unwrap();
    assert_eq!(WINDOW.title, pack.title);
    assert_eq!(WINDOW.host_bg, pack.host_bg());
    assert!(crate::app_id::DRAG_ICON.starts_with(b"\x89PNG"));
}

#[test]
fn log_and_support_are_on_watchdog_and_safe_mode_off() {
    let s = crate::SERVICES;
    assert!(s.log && s.support.is_some() && !s.watchdog && !s.safe_mode);
}

#[test]
fn the_support_bundle_is_redacted() {
    let tmp = tempfile::tempdir().unwrap(); // scratch profile only; dropped at the end
    let profile = tmp.path().join(ID.log_tag);
    let rt = meiux_shell::services::Runtime::start(&crate::SERVICES, &profile, ID.product, "0.0.1");
    rt.log(concat!(
        "open /ho",
        "me/alice/a.wav and C:\\Users\\Bob\\b.wav"
    ));
    rt.log("fetch https://cdn.example/x.zip?sig=SECRET123 done");
    let bundle = rt.support_bundle().unwrap();
    assert!(
        bundle.contains("/home/<user>/a.wav") && bundle.contains("Users\\\\<user>"),
        "{bundle}"
    );
    assert!(bundle.contains("x.zip?<redacted> done"), "{bundle}");
    for secret in ["alice", "Bob", "SECRET123"] {
        assert!(!bundle.contains(secret), "{secret} leaked: {bundle}");
    }
}

#[test]
fn support_on_exposes_support_bundle_and_off_does_not() {
    assert_eq!(
        crate::app_commands(&crate::SERVICES),
        ["support_bundle", "save_diagnostics"]
    );
    assert!(crate::app_commands(&meiux_shell::services::Services::OFF).is_empty());
}

#[test]
fn build_rs_lists_the_registered_commands_and_main_json_grants_support_iff_on() {
    let mut want = meiux_shell::build::SHELL_COMMANDS.to_vec();
    want.extend(crate::app_commands(&crate::SERVICES));
    assert_eq!(
        crate::built::COMMANDS,
        want,
        "build.rs and lib.rs app_commands disagree"
    );
    let caps = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities/main.json");
    let caps = std::fs::read_to_string(caps).unwrap();
    let grants = meiux_shell::build::grants(&caps);
    for grant in ["support-bundle", "save-diagnostics"] {
        assert_eq!(grants.contains(&grant), crate::SERVICES.support.is_some());
    }
}

#[test]
fn the_stub_routes_health_only() {
    assert_eq!(route("GET /v1/health HTTP/1.1\r\n").0, "200 OK");
    assert_eq!(route("POST /v1/health HTTP/1.1\r\n").0, "404 Not Found");
    assert_eq!(route("GET /v1/anything HTTP/1.1\r\n").0, "404 Not Found");
    assert_eq!(route("").0, "404 Not Found");
}

fn get(addr: &str, path: &str) -> String {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn the_stub_serves_on_the_reserved_socket_and_stops() {
    let reserved = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = reserved.local_addr().unwrap().to_string();
    let base = meiux_shell::CoreBase {
        data_dir: std::env::temp_dir(),
        token: "t".into(),
    };
    let started = StubCore::start(base, Some(reserved)).unwrap();
    assert_eq!(StubCore::info(&started).url, Some(format!("http://{addr}")));
    let core = StubCore::default();
    core.keep(started);
    assert!(get(&addr, "/v1/health").starts_with("HTTP/1.1 200 OK"));
    assert!(get(&addr, "/v1/other").starts_with("HTTP/1.1 404"));
    core.stop();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(std::net::TcpStream::connect(&addr).is_err());
}

#[test]
fn the_menu_has_file_view_window() {
    let labels: Vec<_> = crate::menu_template()
        .iter()
        .filter_map(|e| match e {
            meiux_shell::menu::model::Entry::Submenu { label, .. } => Some(*label),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["File", "View", "Window"]);
}
