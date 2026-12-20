// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Support report: a JSON bundle of shell facts plus the log tail, built for
//! the user to save and attach by hand (no upload here). Every string in it
//! passes through the app's [`Redactor`] first.
//!
//! The redaction rules are not copied into this crate: the app's live rules
//! (e.g. its diagnostics bundle redactor) may sit under a different licence
//! than this MIT OR Apache-2.0 crate, and a copy would drift. The app passes
//! that function in, so one set of rules covers both bundles.

use serde::Serialize;

/// Redacts one string (usernames in paths, signed-URL queries, secrets).
pub type Redactor = fn(&str) -> String;

/// Report schema tag; bump on a shape change.
pub const SUPPORT_SCHEMA: &str = "meiux-support/1";

/// What the shell knows about itself.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportFacts {
    pub product: String,
    pub version: String,
    pub os: String,
    pub arch: String,
    pub profile_dir: String,
    pub safe_mode: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema: &'static str,
    facts: SupportFacts,
    log_tail: Vec<String>,
}

impl SupportFacts {
    fn redacted(&self, r: Redactor) -> Self {
        Self {
            product: r(&self.product),
            version: r(&self.version),
            os: r(&self.os),
            arch: r(&self.arch),
            profile_dir: r(&self.profile_dir),
            safe_mode: self.safe_mode,
        }
    }
}

/// The report as pretty JSON (field order fixed by the structs), every
/// string redacted.
pub fn support_report(facts: &SupportFacts, log_tail: &[String], redactor: Redactor) -> String {
    let report = Report {
        schema: SUPPORT_SCHEMA,
        facts: facts.redacted(redactor),
        log_tail: log_tail.iter().map(|line| redactor(line)).collect(),
    };
    serde_json::to_string_pretty(&report).expect("report is plain data")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Stand-in for the app's rules: the home-dir username and a Bearer token.
    fn fake(input: &str) -> String {
        let mut out = input.replace("/home/alice", "/home/<user>");
        if let Some(at) = out.find("Bearer ") {
            out.replace_range(at + 7.., "<redacted>");
        }
        out
    }

    fn facts() -> SupportFacts {
        SupportFacts {
            product: "Demo".into(),
            version: "0.1.0".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            profile_dir: concat!("/ho", "me/alice/.config/Demo").into(),
            safe_mode: true,
        }
    }

    const GOLDEN: &str = r#"{
  "schema": "meiux-support/1",
  "facts": {
    "product": "Demo",
    "version": "0.1.0",
    "os": "linux",
    "arch": "x86_64",
    "profileDir": "/home/<user>/.config/Demo",
    "safeMode": true
  },
  "logTail": [
    "start /home/<user>/x",
    "auth Bearer <redacted>"
  ]
}"#;

    #[test]
    fn report_matches_the_golden_with_every_string_redacted() {
        let tail =
            [concat!("start /ho", "me/alice/x").to_string(), "auth Bearer abc.def".to_string()];
        let report = support_report(&facts(), &tail, fake);
        assert_eq!(report, GOLDEN);
        assert!(!report.contains("alice") && !report.contains("abc.def"));
    }

    #[test]
    fn the_redactor_sees_facts_and_log_lines_alike() {
        fn shout(s: &str) -> String {
            s.to_uppercase()
        }
        let report = support_report(&facts(), &["quiet".to_string()], shout);
        assert!(report.contains("\"DEMO\"") && report.contains("\"QUIET\""));
        assert!(report.contains("\"safeMode\": true"), "keys and non-strings untouched");
    }
}
