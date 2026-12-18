//! Newline-delimited stdio transport with a bounded line reader.

use std::io::{self, BufRead, Read, Write};

use serde_json::Value;

use crate::rpc::{self, RpcError, MAX_LINE};
use crate::Server;

/// One line read from the transport.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Text(String),
    /// Longer than [`MAX_LINE`]; the rest of it was read and dropped.
    TooLong,
    /// Not UTF-8.
    Binary,
    Eof,
}

/// Read one line without ever buffering more than `MAX_LINE + 1` bytes.
pub fn read_line(r: &mut impl BufRead) -> io::Result<Line> {
    let mut buf = Vec::new();
    let limit = u64::try_from(MAX_LINE).unwrap_or(u64::MAX) + 1;
    let n = r.by_ref().take(limit).read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(Line::Eof);
    }
    if buf.last() != Some(&b'\n') && buf.len() > MAX_LINE {
        skip_line(r)?;
        return Ok(Line::TooLong);
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(String::from_utf8(buf).map_or(Line::Binary, Line::Text))
}

/// Drop bytes up to and including the next newline (or EOF).
fn skip_line(r: &mut impl BufRead) -> io::Result<()> {
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok(());
        }
        match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => {
                r.consume(i + 1);
                return Ok(());
            }
            None => {
                let len = chunk.len();
                r.consume(len);
            }
        }
    }
}

/// Serve until EOF: one response line per request line (none for notifications).
pub fn serve(server: &Server, r: &mut impl BufRead, w: &mut impl Write) -> io::Result<()> {
    loop {
        let reply = match read_line(r)? {
            Line::Eof => return Ok(()),
            Line::Text(t) if t.trim().is_empty() => None,
            Line::Text(t) => server.handle(&t),
            Line::TooLong => Some(error(rpc::INVALID_REQUEST, "line too long")),
            Line::Binary => Some(error(rpc::PARSE_ERROR, "parse error")),
        };
        if let Some(line) = reply {
            w.write_all(line.as_bytes())?;
            w.write_all(b"\n")?;
            w.flush()?;
        }
    }
}

fn error(code: i64, msg: &str) -> String {
    rpc::err(&RpcError::new(Value::Null, code, msg))
}
