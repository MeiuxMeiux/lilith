//! Orpheus ffmpeg wrapper, and loudness. ffmpeg never runs here: a fake
//! runner records argv.

use std::cell::RefCell;
use std::path::Path;

use lilith_media::audio::*;

#[derive(Default)]
struct Fake {
    calls: RefCell<Vec<Vec<String>>>,
    code: i32,
    stderr: String,
}

impl Runner for Fake {
    fn run(&self, argv: &[String]) -> std::io::Result<Output> {
        self.calls.borrow_mut().push(argv.to_vec());
        if self.code == 0 && argv.iter().any(|a| a == "ipod") {
            std::fs::write(argv.last().unwrap(), b"aac")?;
        }
        Ok(Output {
            code: Some(self.code),
            stdout: vec![],
            stderr: self.stderr.clone().into_bytes(),
        })
    }
}

fn ff() -> Ffmpeg {
    Ffmpeg {
        bin: "ffmpeg".into(),
        nice: Some(15),
        core_guard: true,
    }
}

#[test]
fn argv_has_core_guard_nice_and_no_shell() {
    let a = ff().argv(Ffmpeg::transcode_args(
        Path::new("-odd name;rm.wav"),
        Path::new("o.m4a"),
    ));
    assert_eq!(
        &a[..6],
        ["prlimit", "--core=1", "nice", "-n", "15", "ffmpeg"]
    );
    assert!(
        a.contains(&"./-odd name;rm.wav".to_owned()),
        "leading dash is not an option"
    );
    for want in ["-map_metadata", "-vn", "aac", "+faststart", "ipod"] {
        assert!(a.iter().any(|x| x == want), "{want}");
    }
    let bare = Ffmpeg {
        nice: None,
        core_guard: false,
        ..ff()
    }
    .argv(vec!["-version".into()]);
    assert_eq!(bare, ["ffmpeg", "-version"]);
}

#[test]
fn transcode_writes_through_part_and_skips_finished() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("Song.m4a");
    let r = Fake::default();
    ff().transcode(&r, Path::new("in.flac"), &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), b"aac");
    assert!(r.calls.borrow()[0]
        .last()
        .unwrap()
        .ends_with("Song.m4a.part"));
    assert!(!d.path().join("Song.m4a.part").exists());
    ff().transcode(&r, Path::new("in.flac"), &out).unwrap();
    assert_eq!(
        r.calls.borrow().len(),
        1,
        "an existing output is kept, ffmpeg not run"
    );
}

#[test]
fn transcode_failure_leaves_no_output() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("Bad.m4a");
    let r = Fake {
        code: 1,
        stderr: "x.flac: Invalid data found".into(),
        ..Fake::default()
    };
    let e = ff().transcode(&r, Path::new("x.flac"), &out).unwrap_err();
    assert!(
        matches!(e, AudioError::Ffmpeg { code: Some(1), ref tail } if tail.contains("Invalid data"))
    );
    assert!(!out.exists());
}

const REPORT: &str = "size=N/A time=00:03:12\n[Parsed_loudnorm_0 @ 0x1]\n{\n\t\"input_i\" : \"-9.84\",\n\t\"input_tp\" : \"0.41\",\n\t\"input_lra\" : \"5.30\",\n\t\"input_thresh\" : \"-20.01\"\n}\n";

#[test]
fn loudness_parses_report_and_caps_gain() {
    let r = Fake {
        stderr: REPORT.into(),
        ..Fake::default()
    };
    let l = ff().loudness(&r, Path::new("a.wav")).unwrap();
    assert_eq!((l.integrated, l.true_peak, l.range), (-9.84, 0.41, 5.30));
    assert!(r.calls.borrow()[0]
        .iter()
        .any(|a| a == "loudnorm=print_format=json"));
    // Quiet track: wants +6 dB to reach -14, but the peak allows only +2.
    let quiet = Loudness {
        integrated: -20.0,
        true_peak: -3.0,
        range: 4.0,
    };
    assert!((quiet.gain_to(-14.0, -1.0) - 2.0).abs() < 1e-9);
    assert!((l.gain_to(-14.0, -1.0) + 4.16).abs() < 1e-9);
    assert!(matches!(
        parse_loudness("no report"),
        Err(AudioError::NoLoudness)
    ));
    let silent = REPORT.replace("\"-9.84\"", "\"-inf\"");
    assert!(matches!(
        parse_loudness(&silent),
        Err(AudioError::NoLoudness)
    ));
}
