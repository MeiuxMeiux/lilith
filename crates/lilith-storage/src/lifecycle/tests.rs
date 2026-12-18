//! Model, guards, golden renders and the plan text. Pure; no I/O except reading goldens.

use std::path::PathBuf;

use super::{diff, render_gcs, render_r2, Action, Change, Lifecycle, LifecycleError, Rule};
use crate::naming::BucketKind;

fn bucket(kind: BucketKind) -> String {
    format!("nocturne-{}", kind.suffix())
}

fn desired(kind: BucketKind) -> Lifecycle {
    Lifecycle::desired(&bucket(kind), kind).unwrap()
}

/// Compare with `tests/golden/lifecycle/<name>`. With `LILITH_BLESS=1` a missing golden
/// is written once; an existing one is never overwritten.
fn golden(name: &str, actual: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/lifecycle");
    let path = dir.join(name);
    if !path.exists() && std::env::var("LILITH_BLESS").as_deref() == Ok("1") {
        std::fs::write(&path, actual).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing {path:?}"));
    assert_eq!(actual, want, "golden {name} differs");
}

#[test]
fn goldens_per_provider_and_kind_are_deterministic() {
    for kind in BucketKind::ALL {
        let s = kind.suffix();
        let (a, b) = (desired(kind), desired(kind));
        assert_eq!(render_r2(&a), render_r2(&b));
        golden(&format!("r2_{s}.xml"), &render_r2(&a));
        golden(&format!("gcs_{s}.xml"), &render_gcs(&a));
        golden(&format!("plan_{s}.txt"), &diff(&[], &a).to_string());
    }
}

#[test]
fn expiry_on_backups_or_media_is_refused_at_build() {
    for p in ["backups/", "media/", "a/backups/", "media/x/"] {
        let e = Rule::new("bad", p, Action::Expire, 30).unwrap_err();
        assert!(matches!(e, LifecycleError::Guard { .. }), "{p}: {e}");
    }
    let whole = Rule::new("bad", "", Action::Expire, 1).unwrap_err();
    assert!(matches!(whole, LifecycleError::Guard { .. }));
    // In media/backups buckets an expiry may only target tmp/.
    for kind in [BucketKind::Media, BucketKind::Backups] {
        let r = Rule::new("old", "daily/", Action::Expire, 7).unwrap();
        let e = Lifecycle::build(&bucket(kind), kind, vec![r]).unwrap_err();
        assert!(matches!(e, LifecycleError::Guard { .. }), "{e}");
    }
    // Aborting multipart uploads never deletes objects, so it is allowed bucket-wide.
    let abort = Rule::new("abort", "", Action::AbortMultipart, 1).unwrap();
    Lifecycle::build("nocturne-backups", BucketKind::Backups, vec![abort]).unwrap();
}

#[test]
fn bad_inputs_are_typed() {
    let bad_prefix = ["tmp", "/tmp/", "tmp//", "../tmp/", "Tmp/", "a b/"];
    for p in bad_prefix {
        let e = Rule::new("x", p, Action::AbortMultipart, 1).unwrap_err();
        assert!(matches!(e, LifecycleError::BadPrefix(_)), "{p}");
    }
    let e = Rule::new("x", "tmp/", Action::Expire, 0).unwrap_err();
    assert!(matches!(e, LifecycleError::BadDays(_)));
    let e = Rule::new("X<y", "tmp/", Action::Expire, 1).unwrap_err();
    assert!(matches!(e, LifecycleError::BadId(_)));
    let e = Lifecycle::desired("nocturne-media", BucketKind::Dl).unwrap_err();
    assert!(matches!(e, LifecycleError::KindMismatch { .. }));
    let t = || Rule::new("tmp", "tmp/", Action::Expire, 1).unwrap();
    let e = Lifecycle::build("nocturne-dl", BucketKind::Dl, vec![t(), t()]).unwrap_err();
    assert!(matches!(e, LifecycleError::DuplicateId(_)));
}

#[test]
fn gfs_and_installers_are_needs_human_not_rules() {
    let b = diff(&[], &desired(BucketKind::Backups));
    assert_eq!(b.needs_human().len(), 1);
    assert!(b
        .to_string()
        .contains("! needs_human  backups-retain: keep 7 daily, 4 weekly"));
    let d = diff(&[], &desired(BucketKind::Dl));
    assert!(d
        .to_string()
        .contains("! needs_human  installers-keep: keep the last 5"));
    for kind in BucketKind::ALL {
        let lc = desired(kind);
        assert!(lc.rules().iter().all(|r| r.id() != "backups-retain"));
        assert!(render_r2(&lc).matches("<Expiration>").count() <= 2);
    }
    assert!(diff(&[], &desired(BucketKind::Media))
        .needs_human()
        .is_empty());
}

#[test]
fn diff_adds_changes_removes_and_keeps() {
    let want = desired(BucketKind::Private);
    let current = vec![
        Rule::new("tmp-expire", "tmp/", Action::Expire, 1).unwrap(),
        Rule::new("rejected-expire", "rejected/", Action::Expire, 7).unwrap(),
        Rule::new("legacy", "old/", Action::Expire, 90).unwrap(),
    ];
    let p = diff(&current, &want);
    assert!(!p.is_noop());
    let kinds: Vec<&str> = p
        .changes()
        .iter()
        .map(|c| match c {
            Change::Add(_) => "add",
            Change::Remove(_) => "remove",
            Change::Update { .. } => "change",
            Change::Keep(_) => "keep",
        })
        .collect();
    assert_eq!(kinds, ["remove", "add", "change", "keep"]);
    let text = p.to_string();
    assert!(text.contains("~ change  rejected-expire: expire objects under rejected/ after 7 days -> expire objects under rejected/ after 30 days"));
    assert!(text.ends_with("summary: 1 add, 1 change, 1 remove, 1 keep, 0 needs_human\n"));
    assert!(diff(want.rules(), &want).is_noop());
}

#[test]
fn xml_text_is_escaped() {
    assert_eq!(
        super::xml::esc("a&b<c>\"d'\u{1}"),
        "a&amp;b&lt;c&gt;&quot;d&apos;"
    );
}
