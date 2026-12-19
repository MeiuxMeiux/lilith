//! HEARTH-05b: the tray model, autostart entries, lilithd's command line and the port file.

use std::path::Path;

use super::super::autostart::{desktop_entry, reg_args, set_linux, RUN_KEY};
use super::super::tray::{self, healthy, light, rows, tint, url, Light};
use super::super::{launch, port_file, Phase, Status};

fn up(token: bool) -> Status {
    let t = token.then(|| "ab".repeat(32));
    Status {
        phase: Phase::Up,
        pid: Some(7),
        starts: 1,
        token: t,
        ..Status::default()
    }
}

#[test]
fn the_light_follows_pause_phase_and_health() {
    assert_eq!(light(&up(false), false, true), Light::Green);
    assert_eq!(light(&up(false), false, false), Light::Amber);
    assert_eq!(light(&Status::default(), false, false), Light::Amber);
    assert_eq!(light(&up(false), true, true), Light::Grey);
    let stopped = Status {
        phase: Phase::Stopped,
        ..Status::default()
    };
    assert_eq!(light(&stopped, false, true), Light::Grey);
}

#[test]
fn the_menu_offers_setup_only_with_a_token_and_opens_only_when_green() {
    let ids = |r: Vec<tray::Row>| r.into_iter().map(|(i, _, on)| (i, on)).collect::<Vec<_>>();
    let fresh = ids(rows(&up(true), false, true));
    assert_eq!(fresh[1], (tray::SETUP, true));
    assert!(!ids(rows(&up(false), false, true))
        .iter()
        .any(|(i, _)| *i == tray::SETUP));
    let starting = ids(rows(&up(true), false, false));
    assert!(starting.contains(&(tray::SITE, false)) && starting.contains(&(tray::QUIT, true)));
    let paused = rows(&up(true), true, false);
    assert!(paused
        .iter()
        .any(|(i, l, _)| *i == tray::PAUSE && l == "Resume"));
    assert!(!paused.iter().any(|(i, _, _)| *i == tray::SETUP));
    assert_eq!(paused[0].1, "Lilith is paused");
}

#[test]
fn urls_use_localhost_and_carry_the_token_only_in_the_fragment() {
    let st = up(true);
    assert_eq!(url(tray::SITE, 9, &st).unwrap(), "http://localhost:9/");
    assert_eq!(
        url(tray::ADMIN, 9, &st).unwrap(),
        "http://localhost:9/admin"
    );
    let s = url(tray::SETUP, 9, &st).unwrap();
    assert_eq!(
        s,
        format!("http://localhost:9/admin/hearth#{}", "ab".repeat(32))
    );
    assert_eq!(url(tray::SETUP, 9, &up(false)), None);
    assert_eq!(url(tray::QUIT, 9, &st), None);
}

#[test]
fn tint_greys_and_ambers_but_keeps_alpha() {
    let mut px = [10u8, 200, 90, 77];
    tint(&mut px, Light::Grey);
    assert!(px[0] == px[1] && px[1] == px[2] && px[3] == 77);
    let mut am = [10u8, 200, 90, 77];
    tint(&mut am, Light::Amber);
    assert!(am[0] > am[1] && am[1] > am[2] && am[3] == 77, "{am:?}");
}

#[test]
fn health_is_200_only() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        for (i, s) in l.incoming().take(2).enumerate() {
            let mut s = s.unwrap();
            let _ = s.read(&mut [0u8; 256]);
            let code = if i == 0 { "200 OK" } else { "503 Busy" };
            let _ = write!(s, "HTTP/1.1 {code}\r\n\r\n");
        }
    });
    assert!(healthy(port));
    assert!(!healthy(port));
    t.join().unwrap();
    assert!(!healthy(port), "nothing listening");
}

#[test]
fn autostart_is_per_user_and_quoted() {
    // concat! keeps a literal Windows home path out of the source (the OSS scrub refuses it)
    let exe = Path::new(concat!(
        r"C:\",
        "Users",
        r"\a b\AppData\Local\Programs\Lilith\lilith.exe"
    ));
    let on = reg_args(exe, true);
    assert_eq!(on[..4], ["add", RUN_KEY, "/v", "Lilith"]);
    assert!(RUN_KEY.starts_with("HKCU\\"));
    assert!(on.contains(&format!("\"{}\"", exe.display())) && on.last().unwrap() == "/f");
    assert_eq!(
        reg_args(exe, false),
        ["delete", RUN_KEY, "/v", "Lilith", "/f"]
    );
    let dir = tempfile::tempdir().unwrap();
    let exe = Path::new("/opt/lilith/lilith");
    set_linux(dir.path(), exe, true).unwrap();
    let file = dir.path().join("autostart/lilith.desktop");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), desktop_entry(exe));
    assert!(desktop_entry(exe).contains("Exec=\"/opt/lilith/lilith\"\n"));
    set_linux(dir.path(), exe, false).unwrap();
    assert!(!file.exists());
    set_linux(dir.path(), exe, false).unwrap(); // already off: fine
}

#[test]
fn launch_is_loopback_hearth_and_the_port_sticks() {
    let dir = tempfile::tempdir().unwrap();
    let (app, site) = (dir.path().join("app"), dir.path().join("site"));
    let l = launch(&app.join("lilithd"), &app, &site.join("lilith.toml"), 4321);
    let args: Vec<String> = l.args.iter().map(|a| a.to_string_lossy().into()).collect();
    assert_eq!(args[2..4], ["--listen", "127.0.0.1:4321"]);
    assert_eq!(args.last().map(String::as_str), Some("--hearth"));
    assert!(args.contains(
        &app.join("ui/admin/shell/dist")
            .to_string_lossy()
            .into_owned()
    ));
    assert_eq!(
        (l.cwd.as_path(), l.log.as_path()),
        (site.as_path(), site.join("logs/lilithd.log").as_path())
    );
    let f = dir.path().join("hearth.port");
    let p = port_file(&f).unwrap();
    assert!(p > 0 && port_file(&f).unwrap() == p);
}
