//! Audio typing by magic bytes; a file name or extension is never consulted.

use super::{AudioError, AudioResult};

/// How many leading bytes [`sniff_audio`] needs to decide.
pub const SNIFF_BYTES: usize = 12;

/// Audio kinds the import accepts, in the order the plan prefers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AudioKind {
    Wav,
    Flac,
    Aiff,
    M4a,
    Ogg,
    Mp3,
}

impl AudioKind {
    /// Rank, best first: lossless masters beat lossy copies; among lossy, AAC/Ogg beat MP3.
    pub fn rank(self) -> u8 {
        self as u8
    }

    /// Lossless kinds can feed a lossless download tier.
    pub fn lossless(self) -> bool {
        matches!(self, Self::Wav | Self::Flac | Self::Aiff)
    }

    /// MIME type of the kind.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Wav => "audio/wav",
            Self::Flac => "audio/flac",
            Self::Aiff => "audio/aiff",
            Self::M4a => "audio/mp4",
            Self::Ogg => "audio/ogg",
            Self::Mp3 => "audio/mpeg",
        }
    }
}

/// Type `head` (the first [`SNIFF_BYTES`] or more of a file) by magic.
pub fn sniff_audio(head: &[u8]) -> AudioResult<AudioKind> {
    let b = head;
    if b.is_empty() {
        return Err(AudioError::Empty);
    }
    let at = |i: usize, m: &[u8]| b.len() >= i + m.len() && &b[i..i + m.len()] == m;
    if at(0, b"RIFF") && at(8, b"WAVE") {
        Ok(AudioKind::Wav)
    } else if at(0, b"fLaC") {
        Ok(AudioKind::Flac)
    } else if at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")) {
        Ok(AudioKind::Aiff)
    } else if at(4, b"ftyp") && (at(8, b"M4A ") || at(8, b"mp42") || at(8, b"isom")) {
        Ok(AudioKind::M4a)
    } else if at(0, b"OggS") {
        Ok(AudioKind::Ogg)
    } else if at(0, b"ID3") || (b.len() >= 2 && b[0] == 0xFF && b[1] & 0xE0 == 0xE0) {
        Ok(AudioKind::Mp3)
    } else {
        Err(AudioError::Unknown)
    }
}
