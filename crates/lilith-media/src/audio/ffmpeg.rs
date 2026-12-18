//! ffmpeg wrapper. This module builds argv and reads the result; a [`Runner`] executes
//! it. No shell is involved, so a path is one argument whatever it contains. Heavy jobs
//! run under `nice` and `prlimit --core=1` (a piped core pattern ignores a core limit
//! of 0, and crash dumps can fill the host disk).

use super::{parse_loudness, AudioError, AudioResult, Loudness, Output, Runner};
use std::path::{Path, PathBuf};

/// How ffmpeg is invoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ffmpeg {
    /// ffmpeg binary (a name on PATH or a full path).
    pub bin: String,
    /// `nice -n <level>` prefix (Unix only); None = no nice.
    pub nice: Option<u8>,
    /// `prlimit --core=1` prefix (Linux only).
    pub core_guard: bool,
}

impl Default for Ffmpeg {
    fn default() -> Self {
        Self {
            bin: "ffmpeg".into(),
            nice: cfg!(unix).then_some(15),
            core_guard: cfg!(target_os = "linux"),
        }
    }
}

fn arg(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if s.starts_with('-') {
        format!("./{s}")
    } else {
        s
    }
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

impl Ffmpeg {
    /// Full argv for ffmpeg `args`, with the nice and core-limit prefixes.
    pub fn argv(&self, args: Vec<String>) -> Vec<String> {
        let mut v = Vec::new();
        if self.core_guard {
            v.extend(strs(&["prlimit", "--core=1"]));
        }
        if let Some(n) = self.nice {
            v.extend(["nice".into(), "-n".into(), n.to_string()]);
        }
        v.push(self.bin.clone());
        v.extend(args);
        v
    }

    /// Stream encode: AAC about 256k in an .m4a container, faststart, no video or cover
    /// track, metadata dropped. `-f ipod` names the container, since `out` may be a temp name.
    pub fn transcode_args(input: &Path, out: &Path) -> Vec<String> {
        let mut v = strs(&["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i"]);
        v.push(arg(input));
        v.extend(strs(&[
            "-vn",
            "-map_metadata",
            "-1",
            "-c:a",
            "aac",
            "-b:a",
            "256k",
            "-movflags",
            "+faststart",
            "-f",
            "ipod",
        ]));
        v.push(arg(out));
        v
    }

    /// One analysis pass of EBU R128 loudness; the report is JSON on stderr.
    pub fn loudness_args(input: &Path) -> Vec<String> {
        let mut v = strs(&["-nostdin", "-hide_banner", "-i"]);
        v.push(arg(input));
        v.extend(strs(&[
            "-af",
            "loudnorm=print_format=json",
            "-vn",
            "-f",
            "null",
            "-",
        ]));
        v
    }

    fn call(&self, r: &dyn Runner, args: Vec<String>) -> AudioResult<Output> {
        let o = r.run(&self.argv(args))?;
        if o.code == Some(0) {
            return Ok(o);
        }
        let err = String::from_utf8_lossy(&o.stderr);
        let tail: String = err
            .chars()
            .rev()
            .take(240)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        Err(AudioError::Ffmpeg {
            code: o.code,
            tail: tail.trim().to_owned(),
        })
    }

    /// Encode `input` to `out` through `<out>.part`, renamed only after ffmpeg succeeds,
    /// so a crash never leaves a half file under the real name. An existing `out` is kept
    /// and nothing runs (reruns skip finished tracks; nothing is overwritten).
    pub fn transcode(&self, r: &dyn Runner, input: &Path, out: &Path) -> AudioResult<PathBuf> {
        if out.exists() {
            return Ok(out.to_path_buf());
        }
        let mut part = out.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        self.call(r, Self::transcode_args(input, &part))?;
        std::fs::rename(&part, out)?;
        Ok(out.to_path_buf())
    }

    /// Measure loudness of `input`.
    pub fn loudness(&self, r: &dyn Runner, input: &Path) -> AudioResult<Loudness> {
        let o = self.call(r, Self::loudness_args(input))?;
        parse_loudness(&String::from_utf8_lossy(&o.stderr))
    }
}
