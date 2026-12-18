//! Child processes for `lilith dev`: spawn, watch, and stop cleanly on Ctrl-C (SIGINT
//! first, kill after a grace period). If one child exits on its own, the rest stop too.

use crate::contract::{Exit, Fail};
use serde_json::{json, Value};
use std::process::{Child, Command};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const GRACE: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(200);

/// (name, argv) of one child.
pub type Spec = (&'static str, Vec<String>);

/// A channel that receives once on Ctrl-C. Once armed (before any child starts), SIGINT
/// no longer kills this process, so the children (same process group) can be waited for.
fn ctrl_c() -> Result<mpsc::Receiver<()>, Fail> {
    use tokio::signal::unix::{signal, SignalKind};
    let err = |e: std::io::Error| Fail::new(Exit::Internal, format!("signal handler: {e}"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .map_err(err)?;
    let mut sigint = {
        let _in_rt = rt.enter();
        signal(SignalKind::interrupt()).map_err(err)?
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        rt.block_on(sigint.recv());
        let _ = tx.send(());
    });
    Ok(rx)
}

fn stop(children: &mut [(&'static str, Child)]) {
    for (_, c) in children.iter_mut() {
        if matches!(c.try_wait(), Ok(None)) {
            let _ = Command::new("kill")
                .args(["-INT", &c.id().to_string()])
                .status();
        }
    }
    let until = Instant::now() + GRACE;
    for (_, c) in children.iter_mut() {
        while matches!(c.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(TICK);
        }
        if matches!(c.try_wait(), Ok(None)) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Run every spec until Ctrl-C or until one exits; returns per-child exit info.
pub fn supervise(specs: &[Spec]) -> Result<Value, Fail> {
    let sig = ctrl_c()?;
    let mut children: Vec<(&'static str, Child)> = Vec::new();
    for (name, argv) in specs {
        let spawned = Command::new(&argv[0]).args(&argv[1..]).spawn();
        match spawned {
            Ok(c) => children.push((name, c)),
            Err(e) => {
                stop(&mut children);
                return Err(Fail::new(
                    Exit::Internal,
                    format!("cannot start {name} ({}): {e}", argv[0]),
                )
                .instruct("lilith doctor"));
            }
        }
    }
    let ended_by = loop {
        if sig.try_recv().is_ok() {
            break None;
        }
        if let Some(n) = children
            .iter_mut()
            .find_map(|(n, c)| (!matches!(c.try_wait(), Ok(None))).then_some(*n))
        {
            break Some(n);
        }
        std::thread::sleep(TICK);
    };
    stop(&mut children);
    let exits: Vec<Value> = children
        .iter_mut()
        .map(|(n, c)| json!({"name": n, "status": c.try_wait().ok().flatten().map(|s| s.to_string())}))
        .collect();
    match ended_by {
        None => Ok(json!({"stopped": "ctrl-c", "children": exits})),
        Some(n) => Err(Fail::new(
            Exit::Internal,
            format!("{n} exited on its own; stopped the rest"),
        )
        .with_data(json!({"children": exits}))),
    }
}
