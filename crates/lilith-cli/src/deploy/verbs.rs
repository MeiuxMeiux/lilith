//! The on-box verbs: flag parsing for preflight, ship, back and prove.

use super::{args, preflight, prove as pv, ship as sh};
use crate::contract::Fail;
use crate::doctor;
use serde_json::Value;

const U_PRE: &str = "lilith deploy preflight --root R [--bin B] [--uid N] [--json]";
const U_SHIP: &str =
    "lilith deploy ship --root R --bin B [--health CMD] [--restart CMD] [--uid N] [--json]";
const U_BACK: &str = "lilith deploy back --root R [--restart CMD] [--json]";
const U_PROVE: &str =
    "lilith deploy prove --root R (--pid N | --pidfile F) [--health CMD] [--json]";

pub fn preflight(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--root", "--bin", "--uid"], U_PRE)?;
    let root = o.path("--root")?;
    let bin = o.get("--bin").map(std::path::PathBuf::from);
    let uid = o.int("--uid")?.unwrap_or_else(preflight::my_uid);
    doctor::result(&preflight::run(
        &root,
        bin.as_deref(),
        uid,
        &preflight::real_owner,
    ))
}

pub fn ship(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(
        rest,
        &["--root", "--bin", "--health", "--restart", "--uid"],
        U_SHIP,
    )?;
    let uid = o.int("--uid")?.unwrap_or_else(preflight::my_uid);
    sh::ship(
        &o.path("--root")?,
        &o.path("--bin")?,
        uid,
        o.get("--health"),
        o.get("--restart"),
    )
}

pub fn back(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--root", "--restart"], U_BACK)?;
    sh::back(&o.path("--root")?, o.get("--restart"))
}

pub fn prove(rest: &[String]) -> Result<Value, Fail> {
    let o = args::parse(rest, &["--root", "--pid", "--pidfile", "--health"], U_PROVE)?;
    let pidfile = o.get("--pidfile").map(std::path::PathBuf::from);
    let pid = pv::pid_from(o.int("--pid")?, pidfile.as_deref()).map_err(|f| f.instruct(U_PROVE))?;
    pv::prove(&o.path("--root")?, pid, o.get("--health"))
}
