//! The lilithd child: one monitor thread spawns it, restarts it after any exit the
//! tray did not ask for (with [`Backoff`]) and on [`Supervisor::stop`] ends it
//! (SIGTERM, then kill after a grace period) and waits, so Quit leaves no process.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use super::child::{spawn, terminate, TICK};
use super::status::Shared;
use super::{parse_line, Backoff, Launch, Line, Phase, Status};

pub struct Supervisor {
    shared: Arc<Shared>,
    monitor: Mutex<Option<JoinHandle<()>>>,
}

impl Supervisor {
    /// Starts the monitor thread; the first spawn happens on it right away.
    pub fn start(launch: Launch, backoff: Backoff) -> std::io::Result<Supervisor> {
        let shared = Arc::new(Shared::default());
        let s = Arc::clone(&shared);
        let monitor = std::thread::Builder::new()
            .name("hearth-supervisor".into())
            .spawn(move || run(&s, &launch, backoff))?;
        Ok(Supervisor {
            shared,
            monitor: Mutex::new(Some(monitor)),
        })
    }

    pub fn status(&self) -> Status {
        self.shared.lock().clone()
    }

    /// Ends the child and the monitor; returns once both are gone. Idempotent.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.wake.notify_all();
        let handle = self
            .monitor
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(s: &Arc<Shared>, launch: &Launch, backoff: Backoff) {
    let mut quick = 0u32;
    while !s.stop.load(Ordering::SeqCst) {
        let began = Instant::now();
        let exit = match spawn(launch) {
            Ok(mut child) => {
                let pid = child.id();
                {
                    let mut st = s.lock();
                    (st.phase, st.pid, st.token, st.setup) = (Phase::Up, Some(pid), None, None);
                    st.starts += 1;
                }
                if let Some(out) = child.stdout.take() {
                    let s2 = Arc::clone(s);
                    let _ = std::thread::Builder::new()
                        .name("hearth-stdout".into())
                        .spawn(move || read(&s2, out, pid));
                }
                watch(s, &mut child)
            }
            Err(e) => format!("could not start: {e}"),
        };
        let mut st = s.lock();
        (st.pid, st.token, st.setup) = (None, None, None);
        st.last_exit = Some(exit);
        if s.stop.load(Ordering::SeqCst) {
            break;
        }
        st.phase = Phase::Starting;
        drop(st);
        quick = if began.elapsed() >= backoff.stable {
            0
        } else {
            quick
        };
        if s.nap(backoff.delay(quick)) {
            break;
        }
        quick = quick.saturating_add(1);
    }
    s.lock().phase = Phase::Stopped;
}

/// Waits for the child to exit (a crash) or for stop (then ends it); says how it ended.
fn watch(s: &Shared, child: &mut Child) -> String {
    loop {
        if s.stop.load(Ordering::SeqCst) {
            return terminate(child);
        }
        match child.try_wait() {
            Ok(Some(status)) => return format!("exited: {status}"),
            Ok(None) => {
                s.nap(TICK);
            }
            Err(e) => return format!("wait failed: {e}"),
        }
    }
}

/// Reads one child's stdout; keeps the token and link only while that child is current.
fn read(s: &Shared, out: ChildStdout, pid: u32) {
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        let mut st = s.lock();
        if st.pid != Some(pid) {
            return;
        }
        match parse_line(&line) {
            Line::Token(t) => st.token = Some(t),
            Line::Setup(l) => st.setup = Some(l),
            Line::Other => {}
        }
    }
}
