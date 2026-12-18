//! The CLI JSON contract (card X12-02), defined once. Every command answers `--json` with
//! `{schema: "lilith.cli/<cmd>@N", ok, data | error{code, message, needs_human?,
//! instruction?}}`; `data` may sit beside `error` when work was partly done (a conflict
//! report). Keys are sorted (serde_json's BTreeMap). Exit codes come only from [`Exit`].

pub mod cmds;
mod exit;
pub mod spec;

pub use exit::{Exit, CONTRACT_VERSION, EXITS};

use serde_json::{json, Map, Value};
use std::process::ExitCode;

/// A failed command: class, one-line message, optional instruction and partial data.
#[derive(Debug)]
pub struct Fail {
    pub exit: Exit,
    pub message: String,
    pub instruction: Option<String>,
    pub data: Option<Value>,
}

impl Fail {
    pub fn new(exit: Exit, message: impl Into<String>) -> Self {
        Fail {
            exit,
            message: message.into(),
            instruction: None,
            data: None,
        }
    }

    pub fn instruct(mut self, how: impl Into<String>) -> Self {
        self.instruction = Some(how.into());
        self
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

/// Schema id for a command, e.g. `lilith.cli/new@1`.
pub fn schema(cmd: &str) -> String {
    let v = spec::COMMANDS
        .iter()
        .find(|c| c.id == cmd)
        .map_or(1, |c| c.version);
    format!("lilith.cli/{cmd}@{v}")
}

/// The envelope for `r`.
pub fn envelope(cmd: &str, r: &Result<Value, Fail>) -> Value {
    let mut m = Map::new();
    m.insert("schema".into(), json!(schema(cmd)));
    m.insert("ok".into(), json!(r.is_ok()));
    match r {
        Ok(d) => {
            m.insert("data".into(), d.clone());
        }
        Err(f) => {
            let mut e = Map::new();
            e.insert("code".into(), json!(f.exit.name()));
            e.insert("message".into(), json!(f.message));
            if f.exit == Exit::NeedsHuman {
                e.insert("needs_human".into(), json!(true));
            }
            if let Some(i) = &f.instruction {
                e.insert("instruction".into(), json!(i));
            }
            m.insert("error".into(), Value::Object(e));
            if let Some(d) = &f.data {
                m.insert("data".into(), d.clone());
            }
        }
    }
    Value::Object(m)
}

/// Print `r` (envelope on stdout with `json`, else `text` + stderr) and map the exit code.
pub fn emit(cmd: &str, json: bool, r: Result<Value, Fail>, text: impl Fn(&Value)) -> ExitCode {
    if json {
        let env = envelope(cmd, &r);
        println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    } else {
        match &r {
            Ok(d) => text(d),
            Err(f) => {
                if let Some(d) = &f.data {
                    text(d);
                }
                eprintln!("{}", f.message);
                if let Some(i) = &f.instruction {
                    eprintln!("next: {i}");
                }
            }
        }
    }
    ExitCode::from(r.as_ref().map_or_else(|f| f.exit.code(), |_| 0))
}
