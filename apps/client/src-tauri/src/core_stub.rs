//! The placeholder Core: no engine, no data, one route. It serves `GET /v1/health`
//! (200, what the Windows smoke probes) on the loopback socket the shell reserved,
//! and 404 for everything else. Replace it with the app's real Core behind the
//! same `CoreWiring` impl.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use meiux_shell::core_start::CoreInfo;
use meiux_shell::{CoreBase, CoreWiring};

/// A served stub: its address, the launch token and the stop flag.
pub struct Served {
    addr: std::net::SocketAddr,
    token: String,
    stop: Arc<AtomicBool>,
}

/// Kept as Tauri state; the exit hook stops it.
#[derive(Default)]
pub struct StubCore(Mutex<Option<Served>>);

impl CoreWiring for StubCore {
    type Config = CoreBase;
    type Started = Served;

    fn config(_app: &tauri::App, base: CoreBase) -> CoreBase {
        base
    }

    fn start(base: CoreBase, reserved: Option<TcpListener>) -> Result<Served, String> {
        let listener = match reserved {
            Some(l) => l,
            None => TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?,
        };
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("stub-core".into())
            .spawn(move || serve(&listener, &flag))
            .map_err(|e| e.to_string())?;
        Ok(Served {
            addr,
            token: base.token,
            stop,
        })
    }

    fn info(s: &Served) -> CoreInfo {
        CoreInfo {
            url: Some(format!("http://{}", s.addr)),
            token: Some(s.token.clone()),
            error: None,
        }
    }

    fn keep(&self, started: Served) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(started);
    }

    fn stop(&self) {
        if let Some(s) = self.0.lock().unwrap_or_else(|p| p.into_inner()).take() {
            s.stop.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect(s.addr); // wakes the blocked accept
        }
    }
}

fn serve(listener: &TcpListener, stop: &AtomicBool) {
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(stream) = stream {
            let _ = answer(stream);
        }
    }
}

/// One request per connection: the request line decides, headers are drained.
pub fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }
    let (status, body) = route(&line);
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// `GET /v1/health` -> 200; anything else -> 404.
pub fn route(request_line: &str) -> (&'static str, &'static str) {
    let mut parts = request_line.split_whitespace();
    match (parts.next(), parts.next()) {
        (Some("GET"), Some("/v1/health")) => ("200 OK", r#"{"ok":true}"#),
        _ => ("404 Not Found", r#"{"error":"not_found"}"#),
    }
}
