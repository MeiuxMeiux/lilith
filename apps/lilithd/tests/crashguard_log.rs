//! W6-03b: one log line format. `lilithd --log-sample` and `lilith log-sample` both print
//! the kernel golden line, byte for byte.

use std::path::PathBuf;
use std::process::Command;

use lilith_kernel::log::GOLDEN;

fn stderr_of(bin: &PathBuf, arg: &str) -> String {
    let out = Command::new(bin).arg(arg).env_clear().output().unwrap();
    assert!(out.status.success(), "{bin:?} {arg}");
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn server_and_cli_print_the_same_golden_line() {
    let server = PathBuf::from(env!("CARGO_BIN_EXE_lilithd"));
    assert_eq!(stderr_of(&server, "--log-sample"), format!("{GOLDEN}\n"));
    // The CLI is another package: build it into the same target dir, then run it.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = Command::new(cargo)
        .args(["build", "-q", "-p", "lilith-cli", "--bin", "lilith"])
        .status()
        .unwrap();
    assert!(ok.success(), "building the CLI");
    let cli = server.with_file_name(format!("lilith{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(stderr_of(&cli, "log-sample"), format!("{GOLDEN}\n"));
}
