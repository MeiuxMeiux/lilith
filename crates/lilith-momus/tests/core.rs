//! W4-01: hit shape (rule id, group, byte span, weight), word count, density, verdicts,
//! kind skips, and a custom rule set through `lint_with`.
use lilith_momus::{lint, lint_with, thresholds, verdict, Kind, RuleSet, Thresholds, Verdict};

const T: Thresholds = Thresholds {
    clean: 4.0,
    heavy: 12.0,
};

#[test]
fn hit_carries_rule_group_span_and_weight() {
    let text = "Nocturne ships. As an AI, I approve.";
    let r = lint(text, Kind::Article);
    let h = r
        .hits
        .iter()
        .find(|h| h.rule == "leak.assistant-self")
        .expect("leak hit");
    assert_eq!(h.group, "wrapper leak");
    assert_eq!(h.weight, 10);
    assert_eq!(&text[h.span.clone()], "As an AI");
    assert_eq!(r.words, 7);
}

#[test]
fn curly_apostrophes_and_case_fold() {
    let r = lint("HERE\u{2019}S THE THING: it works.", Kind::Doc);
    assert!(r.hits.iter().any(|h| h.rule == "rhythm.reveal"));
}

#[test]
fn patterns_do_not_cross_sentences() {
    let r = lint("It is not done. But it's close and it's good.", Kind::Doc);
    assert!(
        r.hits.iter().all(|h| h.group != "contrast construction"),
        "{:?}",
        r.hits
    );
}

#[test]
fn density_uses_a_word_floor_and_weights() {
    let r = lint("Fast \u{2014} quiet.", Kind::Comment);
    assert_eq!(r.weight, 1);
    assert!((r.density - 10.0).abs() < 1e-9, "{}", r.density);
}

#[test]
fn verdict_bands() {
    let mut r = lint("", Kind::Article);
    assert_eq!(r.words, 0);
    assert_eq!(verdict(&r, &T), Verdict::Clean);
    r.density = 4.0;
    assert_eq!(verdict(&r, &T), Verdict::Light);
    r.density = 12.0;
    assert_eq!(verdict(&r, &T), Verdict::Heavy);
}

#[test]
fn clean_prose_is_clean_and_sloppy_prose_is_heavy() {
    let clean = "Nocturne keeps notes on your device. Sync runs when you ask. ".repeat(20);
    let r = lint(&clean, Kind::Article);
    assert_eq!(
        verdict(&r, &thresholds(Kind::Article)),
        Verdict::Clean,
        "{:?}",
        r.hits
    );
    let slop = "Great question! In today's fast-paced world, Nocturne is \
        not just an app, but a tapestry \u{2014} a testament to design. I hope this helps!";
    let r = lint(slop, Kind::Article);
    assert_eq!(verdict(&r, &thresholds(Kind::Article)), Verdict::Heavy);
}

#[test]
fn email_skips_sign_off_rule() {
    let text = "Notes are synced. I hope this helps.";
    assert!(lint(text, Kind::Article)
        .hits
        .iter()
        .any(|h| h.rule == "leak.sign-off"));
    assert!(lint(text, Kind::Email)
        .hits
        .iter()
        .all(|h| h.rule != "leak.sign-off"));
}

#[test]
fn custom_rule_set_and_bad_kind() {
    let src = "[thresholds.doc]\nclean = 1.0\nheavy = 2.0\n[[rule]]\nid = \"x.moon\"\n\
        group = \"stock vocabulary\"\nclass = \"tic\"\nmatch = \"words\"\npatterns = [\"moon * sky\"]\n";
    let set = RuleSet::parse(src).expect("parse");
    let r = lint_with(&set, "The moon in the night sky.", Kind::Doc);
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.hits[0].weight, 1);
    assert!("poem".parse::<Kind>().is_err());
    assert!(RuleSet::parse("[[rule]]\nid = 1\n").is_err());
}
