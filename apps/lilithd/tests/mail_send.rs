//! W1-06a replay: compose -> outbox row -> `mail.send` tick -> recorded Postmark fixture.
//! The token lives only in the vault; the plugin sends a ref the host swaps inside the
//! vault boundary. A broadcast is paid: the $0 default cap holds it. No network.
#![cfg(feature = "mail")]

use crate::rig;

use std::path::Path;

use lilith_kernel::plugins::ports::SecretEgress;
use lilith_plugin_mail::lists::VaultSealer;
use lilith_plugin_mail::send::{self, enqueue, Message, Stream, TOKEN_SECRET};
use lilith_sdk::Plugin;
use rig::{rig, Rig};

/// Fake, runtime-only token (fictional product "Nocturne").
const TOKEN: &str = "nocturne-fake-postmark-token-7c2d40";
const FIXTURE: &str = "POST_api.postmarkapp.com_email-10acead4e72e82ce.http";

fn msg(key: &str, stream: Stream) -> Message {
    Message {
        idem_key: key.into(),
        stream,
        to: "reader@nocturne.example".into(),
        from: "hello@nocturne.example".into(),
        subject: "Welcome to Nocturne".into(),
        text: "Thanks for signing up.".into(),
        html: None,
        headers: Vec::new(),
        unsub: None,
    }
}

/// Copy the mail plugin's recorded Postmark reply into the rig's (temp) fixtures dir.
fn fixtures(r: &Rig) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/mail/tests/fixtures");
    let dst = r.dir.path().join("fixtures");
    std::fs::create_dir_all(&dst).unwrap();
    std::fs::copy(src.join(FIXTURE), dst.join(FIXTURE)).unwrap();
}

fn files_under(dir: &Path, all: &mut Vec<u8>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files_under(&p, all);
        } else if p.file_name().unwrap() != lilith_vault::MASTER_FILE {
            all.extend(std::fs::read(&p).unwrap());
        }
    }
}

type Row = (String, String, Option<String>, Option<String>);

fn outbox(r: &Rig) -> Vec<Row> {
    let q = "SELECT idem_key, status, provider_id, last_error FROM mail_outbox ORDER BY id";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

#[test]
fn compose_drain_hits_fixture_and_the_token_stays_in_the_vault() {
    let r = rig();
    fixtures(&r);
    r.booted.vault.put(TOKEN_SECRET, TOKEN.as_bytes()).unwrap();
    let st = r.booted.state.clone();
    st.plugins.enable("mail").unwrap();
    let mut log = String::new();

    // Compose through the plugin's scoped context, as the admin slice will.
    let (plugins, host) = r.booted.wiring.get().unwrap();
    let scoped = plugins.scoped("mail", host).unwrap();
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).unwrap();
    let now = lilithd::wire::now_ms();
    for (k, s) in [
        ("welcome-1", Stream::Transactional),
        ("news-1", Stream::Broadcast),
    ] {
        log += &format!("{:?}\n", enqueue(&ctx, &sealer, &msg(k, s), now).unwrap());
    }
    let queued = outbox(&r);
    assert!(queued.iter().all(|row| row.1 == "queued"), "{queued:?}");

    // The swap, on the exact request drain builds: ref header -> vault value, inside
    // the egress request only (never a plain header).
    let (m, _) =
        lilith_sdk::Manifest::parse(lilith_plugin_mail::Mail::default().manifest()).unwrap();
    let swap = SecretEgress::new(&host.egress, Some(&host.secrets.0), &host.audit, &m);
    let req = send::postmark::request(&msg("probe", Stream::Transactional), "r@x.example", &[]);
    let wire = swap.resolve(req).unwrap();
    let s = &wire.secrets()[0];
    assert_eq!((wire.secrets().len(), s.ref_name()), (1, TOKEN_SECRET));
    assert_eq!(s.expose(), TOKEN, "the vault value replaced the ref");
    log += &format!("{:?}\n{:?}\n", wire.headers, wire.secrets());
    assert!(!format!("{:?}", wire.headers).contains("lilith-secret-ref"));

    // Drain via the per-minute tick (sync test: the runner builds its own runtime).
    let ran = lilithd::wire::tick(&st.plugins, &lilithd::wire::queue(&st.store), now);
    log += &format!("{ran:?}\n");
    assert_eq!(ran, Ok(1), "one mail.send job ran");
    let done = outbox(&r);
    log += &format!("{done:?}\n");
    assert_eq!(done[0].0, "welcome-1");
    assert_eq!(
        (done[0].1.as_str(), done[0].2.as_deref()),
        ("sent", Some("0a1b2c3d-nocturne-fixture")),
        "the recorded Postmark reply was hit"
    );
    let held = &done[1];
    assert_eq!((held.0.as_str(), held.1.as_str()), ("news-1", "held"));
    assert!(
        held.3.as_deref().unwrap_or("").contains("ledger refused"),
        "{held:?}"
    );

    // Token scan: test log, audit rows, job rows, every data file (master key aside).
    let q = "SELECT actor || action || target || data FROM audit_log";
    let audit: Vec<(String,)> = st.store.read(|c| c.all(q, [])).unwrap();
    let q = "SELECT kind || COALESCE(last_error, '') FROM jobs";
    let jobs: Vec<(String,)> = st.store.read(|c| c.all(q, [])).unwrap();
    log += &format!("{audit:?}\n{jobs:?}\n{:?}\n", r.booted.wiring);
    assert!(!log.contains(TOKEN), "token leaked into the test log");
    let mut disk = Vec::new();
    files_under(r.dir.path(), &mut disk);
    assert!(!disk.is_empty());
    let hit = disk.windows(TOKEN.len()).any(|w| w == TOKEN.as_bytes());
    assert!(!hit, "token plaintext on disk");
}

#[test]
fn disabled_mail_has_no_context_and_the_drain_refuses() {
    let r = rig();
    let err = lilithd::wire::mail::drain(&r.booted.wiring, 0).unwrap_err();
    assert!(err.contains("not enabled"), "{err}");
}
