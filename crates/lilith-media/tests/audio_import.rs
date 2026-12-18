//! Orpheus audio import: magic typing, source ranking, download gating.

use std::path::{Path, PathBuf};

use lilith_media::audio::*;

const WAV: &[u8] = b"RIFF\0\0\0\0WAVEfmt ";
const FLAC: &[u8] = b"fLaC\0\0\0\x22\0\0\0\0";
const M4A: &[u8] = b"\0\0\0\x20ftypM4A \0\0";
const OGG: &[u8] = b"OggS\0\x02\0\0\0\0\0\0";
const MP3: &[u8] = b"ID3\x04\0\0\0\0\0\0\0\0";

#[test]
fn sniff_by_magic_not_name() {
    assert_eq!(sniff_audio(WAV).unwrap(), AudioKind::Wav);
    assert_eq!(sniff_audio(FLAC).unwrap(), AudioKind::Flac);
    assert_eq!(
        sniff_audio(b"FORM\0\0\0\0AIFFCOMM").unwrap(),
        AudioKind::Aiff
    );
    assert_eq!(sniff_audio(M4A).unwrap(), AudioKind::M4a);
    assert_eq!(sniff_audio(OGG).unwrap(), AudioKind::Ogg);
    assert_eq!(sniff_audio(MP3).unwrap(), AudioKind::Mp3);
    assert_eq!(
        sniff_audio(&[0xFF, 0xFB, 0x90, 0x00]).unwrap(),
        AudioKind::Mp3
    );
    assert!(matches!(sniff_audio(b""), Err(AudioError::Empty)));
    assert!(matches!(
        sniff_audio(b"\x89PNG\r\n\x1a\n"),
        Err(AudioError::Unknown)
    ));
    assert!(matches!(
        sniff_audio(b"RIFF\0\0\0\0WEBPVP8 "),
        Err(AudioError::Unknown)
    ));
    assert!(AudioKind::Flac.lossless() && !AudioKind::Mp3.lossless());
}

fn write(dir: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn plan_ranks_sources_and_reports_dups() {
    let d = tempfile::tempdir().unwrap();
    // A lying extension: "Song.wav" holds MP3 bytes, so the FLAC must win.
    let files = [
        write(d.path(), "Night/Song.wav", MP3),
        write(d.path(), "Night/Song.flac", FLAC),
        write(d.path(), "Night/Song.m4a", M4A),
        write(d.path(), "Night/Intro.mp3", MP3),
        write(d.path(), "Dawn/Wake.ogg", OGG),
    ];
    let cands: Vec<_> = files
        .iter()
        .rev()
        .map(|p| candidate(d.path(), p).unwrap())
        .collect();
    let p = plan(cands).unwrap();
    let got: Vec<_> = p.chosen.iter().map(|c| (c.key.as_str(), c.kind)).collect();
    assert_eq!(
        got,
        [
            ("Dawn/Wake", AudioKind::Ogg),
            ("Night/Intro", AudioKind::Mp3),
            ("Night/Song", AudioKind::Flac)
        ]
    );
    assert_eq!(p.dups.len(), 2);
    assert!(p
        .dups
        .iter()
        .all(|x| x.key == "Night/Song" && x.kept.ends_with("Song.flac")));
    // Same input in a different order: same plan.
    let again: Vec<_> = files
        .iter()
        .map(|f| candidate(d.path(), f).unwrap())
        .collect();
    assert_eq!(plan(again).unwrap(), p);
}

#[test]
fn plan_refuses_nothing_and_bad_keys() {
    assert!(matches!(plan(Vec::new()), Err(AudioError::NoSources)));
    let d = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let p = write(other.path(), "x.mp3", MP3);
    assert!(matches!(
        candidate(d.path(), &p),
        Err(AudioError::BadKey(_))
    ));
    let junk = write(d.path(), "notes.mp3", b"just text");
    assert!(matches!(
        candidate(d.path(), &junk),
        Err(AudioError::Unknown)
    ));
}

fn offer() -> Offer {
    Offer {
        stream: Some("media/sha256/aa/stream".into()),
        download: Some(Gated {
            key: "media/sha256/bb/mp3".into(),
            feature: None,
        }),
        lossless: Some(Gated {
            key: "media/sha256/cc/flac".into(),
            feature: Some("supporter".into()),
        }),
    }
}

#[test]
fn download_gated_by_entitlement() {
    let none = |_: &str| false;
    let sup = |f: &str| f == "supporter";
    assert_eq!(
        gate(&offer(), Tier::Stream, none).unwrap().key,
        "media/sha256/aa/stream"
    );
    assert_eq!(
        gate(&offer(), Tier::Download, none).unwrap().tier,
        Tier::Download
    );
    let e = gate(&offer(), Tier::Lossless, none).unwrap_err();
    assert!(
        matches!(e, AudioError::NotEntitled { tier: Tier::Lossless, ref feature } if feature == "supporter")
    );
    assert_eq!(
        gate(&offer(), Tier::Lossless, sup).unwrap().key,
        "media/sha256/cc/flac"
    );
    let mut o = offer();
    o.lossless.as_mut().unwrap().feature = Some(String::new());
    assert!(matches!(
        gate(&o, Tier::Lossless, |_: &str| true),
        Err(AudioError::NotEntitled { .. })
    ));
    assert!(matches!(
        gate(&Offer::default(), Tier::Stream, sup),
        Err(AudioError::Missing(Tier::Stream))
    ));
}
