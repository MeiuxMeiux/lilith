//! W4-01: every rule carries one bad and one good example; the bad one hits that rule,
//! the good one does not. A rule without both examples fails here.
use lilith_momus::{builtin, lint, Kind, GROUPS};

fn hits_rule(text: &str, kind: Kind, id: &str) -> bool {
    lint(text, kind).hits.iter().any(|h| h.rule == id)
}

/// A kind the rule applies to (sign-off rules skip email, for example).
fn kind_for(skip: &[String]) -> Kind {
    Kind::ALL
        .iter()
        .copied()
        .find(|k| !skip.iter().any(|s| s == k.name()))
        .expect("a rule must apply to at least one kind")
}

#[test]
fn every_rule_has_a_bad_and_a_good_example() {
    let set = builtin();
    assert!(!set.rules.is_empty());
    for r in &set.rules {
        assert!(!r.bad.trim().is_empty(), "{}: no bad example", r.id);
        assert!(!r.good.trim().is_empty(), "{}: no good example", r.id);
    }
}

#[test]
fn bad_examples_hit_and_good_examples_do_not() {
    for r in &builtin().rules {
        let k = kind_for(&r.skip);
        assert!(
            hits_rule(&r.bad, k, &r.id),
            "{}: bad example missed: {:?}",
            r.id,
            r.bad
        );
        assert!(
            !hits_rule(&r.good, k, &r.id),
            "{}: good example hit: {:?}",
            r.id,
            r.good
        );
    }
}

#[test]
fn rules_are_well_formed_and_cover_every_group() {
    let set = builtin();
    let mut ids: Vec<&str> = set.rules.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "duplicate rule id");
    for r in &set.rules {
        assert!(
            GROUPS.contains(&r.group.as_str()),
            "{}: unknown group {}",
            r.id,
            r.group
        );
        for s in &r.skip {
            assert!(s.parse::<Kind>().is_ok(), "{}: unknown skip kind {s}", r.id);
        }
    }
    for g in GROUPS {
        assert!(
            set.rules.iter().any(|r| r.group == *g),
            "group {g} has no rule"
        );
    }
    for k in Kind::ALL {
        let t = set
            .thresholds
            .get(k.name())
            .expect("thresholds for every kind");
        assert!(
            t.clean > 0.0 && t.clean < t.heavy,
            "{}: bad thresholds",
            k.name()
        );
    }
}
