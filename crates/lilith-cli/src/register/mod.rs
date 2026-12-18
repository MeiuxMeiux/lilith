//! `lilith register <domain>` (card W8-03, M42 Bootstrap): replaces the manual tail of a
//! new-project runbook. Prints exact DNS rows, the mail plan, name warnings and the owner
//! box; writes nothing unless `--write`, and then only inside the product repo.
//! `lilith ravens probe <host>` checks the name afterwards.

mod names;
mod ownerbox;
mod probe;
mod record;
mod rows;
pub mod spec;

use crate::contract::{cmds::take_json, emit, Exit, Fail};
use serde_json::{json, Value};
use std::process::ExitCode;

const USAGE: &str = "lilith register <domain> [--ip A] [--parent ZONE] [--mail none|send|receive] [--port N] [--host H] [--write [--dir D]] [--json]";
const U_PROBE: &str = "lilith ravens probe <host> [--ip A] [--json]";

fn usage(m: impl Into<String>, u: &str) -> Fail {
    Fail::new(Exit::Usage, m).instruct(u)
}

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = register(&rest);
    emit("register", json, r, |d| {
        println!("{}", d["owner_box"].as_str().unwrap_or(""))
    })
}

pub fn ravens(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = match rest.as_slice() {
        [v, host] if v == "probe" => Ok(probe::run(host, None)),
        [v, host, f, ip] if v == "probe" && f == "--ip" => Ok(probe::run(host, Some(ip))),
        _ => Err(usage(format!("unexpected {rest:?}"), U_PROBE)),
    };
    let r = r.and_then(|c| crate::doctor::result(&c));
    emit("ravens-probe", json, r, |d| println!("{d}"))
}

fn register(rest: &[String]) -> Result<Value, Fail> {
    let mut it = rest.iter();
    let (mut domain, mut ip, mut parent, mut mail, mut port, mut host, mut dir, mut write) = (
        None,
        "<box-ip>".to_string(),
        None,
        "send".to_string(),
        8787u32,
        "<host>".to_string(),
        ".".to_string(),
        false,
    );
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| usage(format!("{a} needs a value"), USAGE))
        };
        match a.as_str() {
            "--write" => write = true,
            "--ip" => ip = val()?,
            "--parent" => parent = Some(val()?),
            "--mail" => mail = val()?,
            "--port" => {
                port = val()?
                    .parse()
                    .map_err(|_| usage("--port wants a number", USAGE))?
            }
            "--host" => host = val()?,
            "--dir" => dir = val()?,
            d if !d.starts_with('-') && domain.is_none() => domain = Some(d.to_string()),
            _ => return Err(usage(format!("unexpected {a:?}"), USAGE)),
        }
    }
    let domain = domain.ok_or_else(|| usage("a domain is required", USAGE))?;
    if !names::valid(&domain) {
        return Err(usage(
            format!("{domain:?} is not a plain lowercase domain"),
            USAGE,
        ));
    }
    if !["none", "send", "receive"].contains(&mail.as_str()) {
        return Err(usage(format!("--mail {mail:?}: none|send|receive"), USAGE));
    }
    if ip != "<box-ip>" && ip.parse::<std::net::Ipv4Addr>().is_err() {
        return Err(usage(format!("--ip {ip:?} is not an IPv4 address"), USAGE));
    }
    if let Some(p) = &parent {
        if !domain.ends_with(&format!(".{p}")) {
            return Err(usage(format!("{domain} is not under --parent {p}"), USAGE));
        }
    }
    let ask = rows::Ask {
        domain: &domain,
        parent: parent.as_deref(),
        ip: &ip,
        mail: &mail,
    };
    let rows = rows::rows(&ask);
    let mut warnings = names::warnings(parent.as_deref().unwrap_or(&domain));
    if ip == "<box-ip>" {
        warnings.push("no --ip: the A row holds a placeholder".into());
    }
    if parent.is_none() && domain.matches('.').count() > 1 {
        warnings.push(format!(
            "{domain} has 3+ labels but no --parent: treated as a root (fine for co.uk-style)"
        ));
    }
    let mut d = json!({
        "domain": domain, "kind": if parent.is_some() { "subdomain" } else { "root" },
        "parent": parent, "ip": ip, "mail": mail, "mail_from": rows::from(&ask), "port": port,
        "rows": rows, "warnings": warnings,
        "renewal": if parent.is_none() { json!({"domain": domain, "remind_days": [30, 7, 1]}) } else { json!(false) },
        "probe": format!("lilith ravens probe {domain} --ip {ip}"),
        "written": false,
    });
    d["owner_box"] = json!(ownerbox::render(&d, &host));
    if write {
        let p = record::write(std::path::Path::new(&dir), &domain, &d)?;
        d["written"] = json!(p.display().to_string());
    }
    Ok(d)
}
