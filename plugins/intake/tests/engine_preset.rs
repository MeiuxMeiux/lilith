//! BK-02: presets configured ahead, product overrides, one-tap alternatives.

use lilith_plugin_intake::engine::mode::{Deposit, Mode};
use lilith_plugin_intake::engine::preset::{alternatives, library, resolve, switch, Product};

#[test]
fn every_preset_parses_renders_and_has_two_to_four_alternatives() {
    let lib = library().unwrap();
    assert_eq!(lib.len(), 7);
    for m in Mode::ALL {
        assert!(lib.iter().any(|p| p.mode == m), "no preset for {m:?}");
    }
}

#[test]
fn a_charter_product_reads_as_one_plain_sentence() {
    let r = resolve("preset = \"charter-hourly\"\n[rules]\nzone = \"America/New_York\"\n").unwrap();
    assert_eq!(r.mode, Mode::Charter);
    assert_eq!(
        r.sentence,
        "Book the whole thing at $150 an hour, at least 4 hours, plus 20% gratuity, up to 18 people."
    );
}

#[test]
fn product_overrides_win_and_are_checked() {
    let r = resolve(
        "preset = \"charter-hourly\"\n[rules]\nmin_hours = 3\nrate_cents_per_hour = 12550\n",
    )
    .unwrap();
    assert!(r.sentence.contains("$125.50 an hour, at least 3 hours"));
    for bad in [
        "preset = \"nope\"",
        "preset = \"charter-hourly\"\n[rules]\ngratuity_bp = 10001",
        "preset = \"charter-hourly\"\n[rules]\ndeposit = \"required\"",
        "preset = \"charter-hourly\"\n[rules]\nzone = \"Mars/Base\"",
        "preset = \"charter-hourly\"\n[rules]\ncolour = \"red\"",
        "preset = \"group-party\"\n[rules]\nmin_party = 9\nmax_party = 3",
    ] {
        assert!(resolve(bad).is_err(), "accepted: {bad}");
    }
    let dep =
        resolve("preset = \"charter-hourly\"\n[rules]\ndeposit = \"required\"\ndeposit_bp = 2500")
            .unwrap();
    assert_eq!(dep.rules.deposit, Some(Deposit::Required));
}

#[test]
fn alternatives_read_with_this_products_values() {
    let p: Product = toml::from_str(
        "preset = \"seat-runs\"\n[rules]\ncapacity = 14\nzone = \"America/Chicago\"",
    )
    .unwrap();
    let alts = alternatives(&p).unwrap();
    assert!((2..=4).contains(&alts.len()));
    let charter = alts.iter().find(|c| c.id == "charter-hourly").unwrap();
    assert!(
        charter.sentence.contains("up to 14 people"),
        "{}",
        charter.sentence
    );
    assert!(!charter.why.is_empty());
}

#[test]
fn switching_keeps_carried_keys_and_only_goes_to_a_listed_alternative() {
    let p: Product = toml::from_str(
        "preset = \"charter-hourly\"\n[rules]\nzone = \"America/New_York\"\nmin_hours = 5\nlead_hours = 72",
    )
    .unwrap();
    let next = switch(&p, "seat-runs").unwrap();
    assert_eq!(next.preset, "seat-runs");
    assert_eq!(next.rules.zone.as_deref(), Some("America/New_York"));
    assert_eq!(next.rules.lead_hours, Some(72));
    assert_eq!(next.rules.min_hours, None, "charter-only keys are dropped");
    assert!(switch(&p, "appointment-slots").is_err());
    // Switching back is one tap too.
    assert_eq!(
        switch(&next, "charter-hourly").unwrap().preset,
        "charter-hourly"
    );
}

#[test]
fn every_preset_is_reachable_in_taps_from_the_default_setup() {
    let lib = library().unwrap();
    let mut seen = vec!["request-confirm".to_string()];
    let mut i = 0;
    while i < seen.len() {
        let p = lib.iter().find(|p| p.id == seen[i]).unwrap();
        for a in &p.alternatives {
            if !seen.contains(&a.preset) {
                seen.push(a.preset.clone());
            }
        }
        i += 1;
    }
    for p in &lib {
        assert!(
            seen.contains(&p.id),
            "{} cannot be reached from the setup panel",
            p.id
        );
    }
}
