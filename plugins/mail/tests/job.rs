//! The `mail.send` job kind: registered by the plugin, inert until the host wires it,
//! and when wired it drains the outbox.

use crate::common;

use std::sync::Arc;

use common::{block_on, msg, Fx, NOW};
use lilith_sdk::Plugin;
use mail::send::{drain, enqueue, outbox, Limits, Status, Stream};
use mail::{Mail, JOB_BACKFILL, JOB_SEND};

#[test]
fn unwired_job_fails_instead_of_dropping_mail() {
    let jobs = Mail::default().jobs();
    let kinds: Vec<&str> = jobs.iter().map(|j| j.kind.as_str()).collect();
    assert_eq!(kinds, [JOB_SEND, JOB_BACKFILL]);
    assert!(jobs.iter().all(|j| (j.run)("").is_err()));
}

#[test]
fn wired_job_drains_the_outbox() {
    let fx = Arc::new(Fx::new());
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("job-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    let f = fx.clone();
    let plugin = Mail::with_runner(move |_payload| {
        block_on(drain(&f.ctx(), &f.sealer, Limits::default(), NOW))
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
    let job = plugin.jobs().remove(0);
    (job.run)("").unwrap();
    let st = outbox::status(&fx.ctx(), "job-1").unwrap();
    assert_eq!(st, Some(Status::Sent));
}
