//! Threading: References / In-Reply-To first, then sender + normalized subject within 90
//! days, per address; a reply reopens a done thread.

mod boxes_fx;

use boxes_fx::Bx;
use mail::boxes::ids::{msg_ids, norm_subject};
use mail::boxes::thread::SUBJECT_WINDOW_MS;

fn threads(bx: &Bx) -> Vec<i64> {
    bx.routed().into_iter().map(|r| r.2).collect()
}

#[test]
fn references_then_subject_then_new() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.post("reply_refs.json", 10);
    bx.post("reply_subject.json", 20);
    bx.post("other_sender.json", 30);
    let t = threads(&bx);
    assert_eq!(
        t[..3],
        [t[0], t[0], t[0]],
        "refs, then subject, join the first"
    );
    assert_ne!(
        t[3], t[0],
        "same subject from another sender is a new thread"
    );
    let last: Vec<(i64, String)> =
        bx.rows("SELECT last_ms - created_ms, counterpart FROM mail_threads ORDER BY id");
    assert_eq!(last[0], (20, "fan@listener.example".into()));
}

#[test]
fn subject_threading_ends_after_the_window() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.post("reply_subject.json", SUBJECT_WINDOW_MS + 1);
    let t = threads(&bx);
    assert_ne!(t[0], t[1]);
}

#[test]
fn a_reply_reopens_a_done_thread_but_not_spam() {
    let bx = Bx::new();
    bx.post("first.json", 0);
    bx.sql("UPDATE mail_threads SET state = 'done'");
    bx.post("reply_refs.json", 1);
    let s: Vec<(String,)> = bx.rows("SELECT state FROM mail_threads");
    assert_eq!(s[0].0, "open");
    bx.sql("UPDATE mail_threads SET state = 'spam'");
    bx.post("reply_subject.json", 2);
    let s: Vec<(String,)> = bx.rows("SELECT state FROM mail_threads");
    assert_eq!((s.len(), s[0].0.as_str()), (1, "spam"));
}

#[test]
fn ids_and_subjects() {
    assert_eq!(
        msg_ids("<a@x> junk <b c@y> <d@z>"),
        ["<a@x>", "<d@z>"],
        "spaced ids are not ids"
    );
    assert_eq!(
        norm_subject("RE: Fwd[2]:  booking FOR march"),
        "booking for march"
    );
    assert_eq!(norm_subject("Re: Re: SV:Aw: hi"), "hi");
    assert_eq!(norm_subject("Rehearsal: Friday"), "rehearsal: friday");
    assert_eq!(norm_subject("Re[x]: odd"), "re[x]: odd");
}
