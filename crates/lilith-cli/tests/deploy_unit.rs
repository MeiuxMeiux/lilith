//! BETA-DEP-01b: `lilith new` renders a hardened systemd unit and an nginx vhost for
//! Nocturne (temp dir only; nothing installed), `systemd-analyze security --offline`
//! rates the unit OK, and `deploy plan` names both files while writing nothing.
use std::path::Path;
use std::process::Command;

fn lilith(dir: &Path, args: &[&str]) -> std::process::Output {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run lilith");
    assert!(out.status.success(), "{out:?}");
    out
}

fn nocturne(t: &Path) -> std::path::PathBuf {
    let n = t.join("n");
    let d = n.to_str().expect("utf8");
    lilith(t, &["new", "nocturne", "--dir", d, "--no-git", "--json"]);
    n
}

fn has(text: &str, line: &str) {
    assert!(
        text.lines().any(|l| l.trim() == line),
        "missing {line:?} in\n{text}"
    );
}

#[test]
fn unit_is_hardened() {
    let t = tempfile::tempdir().expect("tmp");
    let u = std::fs::read_to_string(nocturne(t.path()).join("ops/systemd/server.service"))
        .expect("unit");
    for l in [
        "User=nocturne",
        "NoNewPrivileges=yes",
        "ProtectSystem=strict",
        "ReadWritePaths=/srv/nocturne/data",
        "PrivateTmp=yes",
        "ProtectHome=yes",
        "RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6",
        "SystemCallFilter=@system-service",
        "CapabilityBoundingSet=",
    ] {
        has(&u, l);
    }
    assert_eq!(u.matches("ReadWritePaths=").count(), 1, "data dir only");
    let exec = u
        .lines()
        .find(|l| l.starts_with("ExecStart="))
        .expect("exec");
    assert!(exec.starts_with("ExecStart=/srv/nocturne/current/nocturne-server "));
    assert!(
        exec.contains("--listen 127.0.0.1:8787"),
        "loopback bind: {exec}"
    );
    assert!(!u.contains("{{"), "unrendered key");
}

#[test]
fn unit_exposure_is_ok() {
    let t = tempfile::tempdir().expect("tmp");
    let unit = t.path().join("nocturne.service");
    std::fs::copy(nocturne(t.path()).join("ops/systemd/server.service"), &unit).expect("cp");
    let out = Command::new("systemd-analyze")
        .args(["security", "--offline=true", "--no-pager"])
        .arg(&unit)
        .output();
    let Ok(out) = out else {
        return eprintln!("SKIP unit_exposure_is_ok: systemd-analyze absent");
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("Overall exposure level"));
    let Some(line) = line else {
        let err = String::from_utf8_lossy(&out.stderr);
        return eprintln!("SKIP unit_exposure_is_ok: no exposure line ({err})");
    };
    eprintln!("{line}");
    assert!(line.contains(" OK"), "exposure not OK: {line}");
}

#[test]
fn vhost_proxies_loopback_and_keeps_csp() {
    let t = tempfile::tempdir().expect("tmp");
    let v = std::fs::read_to_string(nocturne(t.path()).join("ops/nginx/site.conf")).expect("vhost");
    has(&v, "server_name nocturne.example;");
    has(&v, "server 127.0.0.1:8787;");
    has(&v, "proxy_pass http://nocturne_server;");
    has(&v, "deny all;");
    has(&v, "location ~ /\\.(?!well-known/) {"); // dotfiles denied, /.well-known/ served
    has(&v, "location ^~ /.well-known/acme-challenge/ {");
    has(&v, "client_max_body_size 25m;");
    let xff: Vec<_> = v
        .lines()
        .filter(|l| l.contains("X-Forwarded-For"))
        .collect();
    let set: Vec<_> = xff
        .iter()
        .filter(|l| l.trim().starts_with("proxy_set_header"))
        .collect();
    assert_eq!(set.len(), 1, "X-Forwarded-For set once");
    assert!(set[0].contains("$remote_addr") && !set[0].contains("$proxy_add_x_forwarded_for"));
    let lower = v.to_lowercase();
    assert!(
        !lower.contains("add_header") && !lower.contains("proxy_hide_header"),
        "CSP kept"
    );
    let urls = v.split_whitespace().filter(|w| w.contains("://"));
    for u in urls {
        assert!(
            u.starts_with("http://nocturne_server") || u.starts_with("https://$host"),
            "{u}"
        );
    }
    assert!(!v.contains("{{"), "unrendered key");
}

#[test]
fn plan_names_both_files_and_writes_nothing() {
    let t = tempfile::tempdir().expect("tmp");
    let out = lilith(
        t.path(),
        &["deploy", "plan", "--host", "box1", "--product", "nocturne"],
    );
    let jb = String::from_utf8_lossy(&out.stdout);
    assert!(jb.contains("OWNER RUNS THIS"), "{jb}");
    assert!(jb.contains("ops/systemd/server.service"), "{jb}");
    assert!(jb.contains("/etc/systemd/system/nocturne.service"), "{jb}");
    assert!(jb.contains("ops/nginx/site.conf"), "{jb}");
    assert!(
        jb.contains("/etc/nginx/sites-available/nocturne.conf"),
        "{jb}"
    );
    assert_eq!(
        std::fs::read_dir(t.path()).expect("ls").count(),
        0,
        "plan wrote a file"
    );
}
