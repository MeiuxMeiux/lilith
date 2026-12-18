//! Loudness from ffmpeg's `loudnorm=print_format=json` report (EBU R128). The report is
//! the last `{...}` block on stderr; numbers arrive as quoted strings.

use super::{AudioError, AudioResult};

/// Integrated loudness, true peak and loudness range of one track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// Integrated loudness, LUFS.
    pub integrated: f64,
    /// True peak, dBTP.
    pub true_peak: f64,
    /// Loudness range, LU.
    pub range: f64,
}

impl Loudness {
    /// Gain in dB that brings this track to `target` LUFS without pushing the true peak
    /// above `ceiling` dBTP (players apply it; files are never rewritten for it).
    pub fn gain_to(&self, target: f64, ceiling: f64) -> f64 {
        let want = target - self.integrated;
        let room = ceiling - self.true_peak;
        want.min(room)
    }
}

fn field(block: &str, name: &str) -> Option<f64> {
    let at = block.find(&format!("\"{name}\""))? + name.len() + 2;
    let rest = block[at..].trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let end = rest.find(|c: char| c == '"' || c == ',' || c == '}' || c.is_whitespace())?;
    let v: f64 = rest[..end].parse().ok()?;
    v.is_finite().then_some(v)
}

/// Parse the loudnorm report out of ffmpeg's stderr. Silence (`-inf`) has no loudness
/// and is refused, like a missing report.
pub fn parse_loudness(stderr: &str) -> AudioResult<Loudness> {
    let start = stderr.rfind('{').ok_or(AudioError::NoLoudness)?;
    let end = stderr[start..].find('}').ok_or(AudioError::NoLoudness)? + start;
    let block = &stderr[start..=end];
    Ok(Loudness {
        integrated: field(block, "input_i").ok_or(AudioError::NoLoudness)?,
        true_peak: field(block, "input_tp").ok_or(AudioError::NoLoudness)?,
        range: field(block, "input_lra").ok_or(AudioError::NoLoudness)?,
    })
}
