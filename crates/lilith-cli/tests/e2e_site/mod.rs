//! BETA-NEW-01 helpers: temp-dir keeper, timing, offline-skip detection, server boot probe;
//! DOGFOOD-06: `seed [--update]` runs and the probe checks the home page's text.
#![allow(dead_code)]
pub mod lighthouse;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Keeps the temp dir when the test panics; removes it only after a clean pass.
pub struct Keep(pub Option<tempfile::TempDir>);
impl Drop for Keep {
    fn drop(&mut self) {
        if let (true, Some(t)) = (std::thread::panicking(), self.0.take()) {
            let kept = t.keep();
            eprintln!("beta-factory: FAILED, temp dir kept: {}", kept.display());
        }
    }
}

/// Kills the server on every exit path.
pub struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn step(name: &str, t0: Instant) {
    let s = t0.elapsed().as_secs_f64();
    eprintln!("beta-factory: {name} ok in {s:.1}s");
}

/// `du -sb` of `p`, in bytes.
pub fn du(p: &Path) -> u64 {
    let out = Command::new("du").arg("-sb").arg(p).output().expect("du");
    let s = String::from_utf8_lossy(&out.stdout);
    s.split('\t')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// Offline-build failure lines that point at the network, if any.
pub const NET: [&str; 4] = [
    "--offline",
    "offline mode",
    "failed to download",
    "resolve host",
];
pub fn network_need(log: &str) -> Option<&str> {
    log.lines().find(|l| NET.iter().any(|h| l.contains(h)))
}

fn free_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    l.local_addr().expect("addr").port()
}

/// Status code and whole response of `GET /` at `addr`, or None while nothing answers.
fn get_root(addr: &str) -> Option<(u16, String)> {
    let mut s = TcpStream::connect(addr).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let req = format!("GET / HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).ok()?;
    let mut all = String::new();
    s.read_to_string(&mut all).ok()?;
    Some((all.get(9..12)?.parse().ok()?, all))
}

/// The generated server with `args`, a bare env (boot refuses secret-looking env vars).
fn server(dir: &Path, target: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(target.join("debug/demo-server"));
    c.args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin");
    c
}

/// `demo-server seed [--update]`: (exit ok, stdout + stderr).
pub fn seed(dir: &Path, target: &Path, update: bool) -> (bool, String) {
    let args: &[&str] = if update {
        &["seed", "--update"]
    } else {
        &["seed"]
    };
    let out = server(dir, target, args)
        .output()
        .expect("demo-server seed");
    let log = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    eprintln!("seed| {}", log.trim_end().replace('\n', "\nseed| "));
    (out.status.success(), log.into_owned())
}

/// Boot, wait for the setup link and `GET /` = 200 whose page contains `want`, stop.
pub fn boot(dir: &Path, target: &Path, want: &str) {
    boot_with(dir, target, want, |_| {});
}

/// boot, then `with(addr)` while the server is still up (W4-06b: Lighthouse).
pub fn boot_with(dir: &Path, target: &Path, want: &str, with: impl FnOnce(&str)) {
    let addr = format!("127.0.0.1:{}", free_port());
    let child = server(dir, target, &["--config", "lilith.toml", "--listen", &addr])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("start demo-server: {e}"));
    let mut srv = Server(child);
    let out = srv.0.stdout.take().expect("stdout");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = tx.send(l);
        }
    });
    let until = Instant::now() + Duration::from_secs(60);
    let (mut link, mut got) = (false, None);
    while Instant::now() < until && !(link && got.is_some()) {
        assert!(matches!(srv.0.try_wait(), Ok(None)), "server exited early");
        while let Ok(l) = rx.try_recv() {
            link |= l.trim_start().starts_with("http") && l.contains("/setup");
            eprintln!(
                "server| {}",
                if l.contains("/setup") {
                    "<setup link>"
                } else {
                    &l
                }
            );
        }
        got = got.or_else(|| get_root(&addr));
        std::thread::sleep(Duration::from_millis(200));
    }
    let (code, page) = got.unwrap_or_default();
    assert_eq!(code, 200, "GET / on {addr}");
    assert!(page.contains(want), "GET / lacks {want:?}:\n{page}");
    assert!(link, "no setup link printed");
    with(&addr);
}
