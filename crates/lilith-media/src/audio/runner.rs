//! Process runner for ffmpeg: argv in, exit code and output back. No shell.

use std::process::{Command, Stdio};

/// What a finished process left behind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs one argv (program first) to completion.
pub trait Runner {
    fn run(&self, argv: &[String]) -> std::io::Result<Output>;
}

/// The real runner: no shell, stdin closed.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, argv: &[String]) -> std::io::Result<Output> {
        let (prog, args) = argv
            .split_first()
            .ok_or_else(|| std::io::Error::other("empty argv"))?;
        let o = Command::new(prog)
            .args(args)
            .stdin(Stdio::null())
            .output()?;
        Ok(Output {
            code: o.status.code(),
            stdout: o.stdout,
            stderr: o.stderr,
        })
    }
}
