//! Malformed JSON-RPC and oversized lines get error responses, never a panic.

mod common;

use std::io::Cursor;

use common::rig;
use lilith_mcp::rpc::MAX_LINE;
use lilith_mcp::stdio::{read_line, serve, Line};
use lilith_mcp::Scope;
use serde_json::Value;

fn run(input: &[u8]) -> Vec<Value> {
    let r = rig();
    let s = r.server(&r.mint(&[Scope::UsersView]).token);
    let mut out = Vec::new();
    serve(&s, &mut Cursor::new(input.to_vec()), &mut out).unwrap();
    String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn malformed_requests_get_typed_errors() {
    let cases: &[(&str, i64)] = &[
        ("{", -32700),
        ("[]", -32600),
        (
            "[{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}]",
            -32600,
        ),
        ("42", -32600),
        ("{\"jsonrpc\":\"1.0\",\"id\":1,\"method\":\"ping\"}", -32600),
        (
            "{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":\"ping\"}",
            -32600,
        ),
        ("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":7}", -32600),
        (
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":[1]}",
            -32600,
        ),
        ("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"nope\"}", -32601),
        (
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\"}",
            -32602,
        ),
        (
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\
          \"params\":{\"name\":\"users.list\",\"arguments\":3}}",
            -32602,
        ),
    ];
    let input: String = cases.iter().map(|(l, _)| format!("{l}\n")).collect();
    let replies = run(input.as_bytes());
    assert_eq!(replies.len(), cases.len());
    for (reply, (line, code)) in replies.iter().zip(cases) {
        assert_eq!(reply["error"]["code"], *code, "{line} -> {reply}");
    }
}

#[test]
fn oversized_line_is_dropped_and_the_stream_continues() {
    let mut input = vec![b'x'; MAX_LINE + 10];
    input.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
    let replies = run(&input);
    assert_eq!(replies[0]["error"]["code"], -32600);
    assert_eq!(replies[0]["error"]["message"], "line too long");
    assert_eq!(replies[1]["id"], 2);
    let mut c = Cursor::new(vec![b'y'; MAX_LINE * 2]);
    assert_eq!(read_line(&mut c).unwrap(), Line::TooLong);
    assert_eq!(read_line(&mut c).unwrap(), Line::Eof);
}

#[test]
fn notifications_and_initialize() {
    let input = b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n\
        {\"jsonrpc\":\"2.0\",\"id\":\"a\",\"method\":\"initialize\",\"params\":{}}\n\n\xff\xfe\n";
    let replies = run(input);
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[1]["error"]["code"], -32700);
}

/// Seeded xorshift fuzz: random bytes, mutated valid requests, deep nesting.
#[test]
fn seeded_fuzz_never_panics() {
    let base = br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"users.list","arguments":{"dry_run":true}}}"#;
    let mut input = Vec::new();
    for seed in [1u64, 7, 42, 1337, 0xdead_beef] {
        let mut x = seed;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..40 {
            let mut line = base.to_vec();
            for _ in 0..(next() % 6) {
                let i = (next() as usize) % line.len();
                line[i] = (next() % 256) as u8;
            }
            line.retain(|b| *b != b'\n');
            input.extend(line);
            input.push(b'\n');
        }
    }
    input.extend("[".repeat(10_000).as_bytes());
    input.push(b'\n');
    let replies = run(&input);
    assert!(replies.len() > 150, "{}", replies.len());
    assert!(replies.iter().all(|r| r["jsonrpc"] == "2.0"));
}
