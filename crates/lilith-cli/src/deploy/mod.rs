//! `lilith deploy plan|preflight|ship|back|prove` (card W8-01, Janus). The plan is text for
//! the owner; the other verbs run on the box against one deploy root (see layout.rs). No verb
//! touches DNS, a remote host or the network; nothing is ever deleted.

mod args;
mod layout;
mod plan;
mod preflight;
mod prove;
mod ship;
pub mod spec;
mod verbs;

use crate::contract::{cmds::take_json, emit, Exit, Fail};
use serde_json::Value;
use std::process::ExitCode;

const U_PLAN: &str = "lilith deploy plan --host H [--product P] [--bin B] [--root R] [--unit U] [--health URL] [--json]";

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let tail = rest.get(1..).unwrap_or_default();
    let (id, r) = match rest.first().map(String::as_str) {
        Some("plan") => ("deploy-plan", plan_cmd(tail)),
        Some("preflight") => ("deploy-preflight", verbs::preflight(tail)),
        Some("ship") => ("deploy-ship", verbs::ship(tail)),
        Some("back") => ("deploy-back", verbs::back(tail)),
        Some("prove") => ("deploy-prove", verbs::prove(tail)),
        v => {
            let f = Fail::new(Exit::Usage, format!("unknown deploy verb {v:?}"))
                .instruct("lilith deploy plan|preflight|ship|back|prove");
            ("help", Err(f))
        }
    };
    emit(id, json, r, |d| println!("{}", text(d)))
}

fn text(d: &Value) -> String {
    if let Some(b) = d["owner_box"].as_str() {
        return b.to_string();
    }
    match d.as_object() {
        Some(m) => m
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join("\n"),
        None => d.to_string(),
    }
}

fn product_name() -> Option<String> {
    let t: toml::Table = std::fs::read_to_string("lilith.toml").ok()?.parse().ok()?;
    Some(t.get("product")?.get("name")?.as_str()?.to_string())
}

fn plan_cmd(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(
        rest,
        &[
            "--host",
            "--product",
            "--bin",
            "--root",
            "--unit",
            "--health",
        ],
        U_PLAN,
    )?;
    let host = o.need("--host")?.to_string();
    let product = o
        .get("--product")
        .map(str::to_string)
        .or_else(product_name)
        .unwrap_or_else(|| "product".into());
    let word = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.@/:".contains(c))
    };
    for v in [&host, &product] {
        if !word(v) {
            return Err(
                Fail::new(Exit::Usage, format!("{v:?} is not a plain name")).instruct(U_PLAN)
            );
        }
    }
    let p = plan::Plan {
        bin: o.get("--bin").unwrap_or(&product).to_string(),
        root: o
            .get("--root")
            .map_or_else(|| format!("/srv/{product}"), str::to_string),
        unit: o
            .get("--unit")
            .map_or_else(|| format!("{product}.service"), str::to_string),
        health: o
            .get("--health")
            .unwrap_or("http://127.0.0.1:8787/healthz")
            .to_string(),
        host,
        product,
    };
    Ok(plan::build(&p))
}
