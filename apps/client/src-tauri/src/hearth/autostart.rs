//! Start Lilith at sign-in: on Windows the per-user Run key (no admin rights, set with
//! the system's own reg.exe so no new dependency), on Linux an XDG autostart entry.
//! The installer ticks it on (HEARTH-10); the builders here are what both write.

use std::path::Path;

/// The Run key value name and key path (HKCU only: never machine-wide).
pub const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
pub const VALUE: &str = "Lilith";

/// reg.exe arguments that set (`on`) or delete the Run value for `exe`.
pub fn reg_args(exe: &Path, on: bool) -> Vec<String> {
    let mut a = vec![if on { "add" } else { "delete" }.into(), RUN_KEY.into()];
    a.extend(["/v".into(), VALUE.into()]);
    if on {
        let quoted = format!("\"{}\"", exe.display());
        a.extend(["/t".into(), "REG_SZ".into(), "/d".into(), quoted]);
    }
    a.push("/f".into());
    a
}

/// `~/.config/autostart/lilith.desktop` contents for `exe`.
pub fn desktop_entry(exe: &Path) -> String {
    let exe = exe.display().to_string().replace('"', "");
    format!(
        "[Desktop Entry]\nType=Application\nName=Lilith\nExec=\"{exe}\"\n\
         X-GNOME-Autostart-enabled=true\nNoDisplay=true\n"
    )
}

/// Writes or removes the Linux entry under `config_home` (the XDG config dir).
pub fn set_linux(config_home: &Path, exe: &Path, on: bool) -> std::io::Result<()> {
    let file = config_home.join("autostart").join("lilith.desktop");
    if !on {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    std::fs::create_dir_all(config_home.join("autostart"))?;
    std::fs::write(file, desktop_entry(exe))
}

/// Sets the Run value with reg.exe (Windows only).
#[cfg(windows)]
pub fn set_windows(exe: &Path, on: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let ok = std::process::Command::new("reg")
        .args(reg_args(exe, on))
        .creation_flags(0x0800_0000)
        .status()?
        .success();
    ok.then_some(())
        .ok_or_else(|| std::io::Error::other("reg.exe refused"))
}
