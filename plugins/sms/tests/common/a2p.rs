//! A2P fixtures: the fictional "Nocturne" brand and a campaign that passes every rule.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use lilith_ledger::prices::Prices;
use lilith_plugin_sms::a2p_form::{Brand, Campaign};
use lilith_plugin_sms::{A2p, FakeA2p};
use lilith_store::AuditSink;

use super::{config, Rig};

pub fn brand() -> Brand {
    Brand {
        legal_name: "Nocturne Labs LLC".into(),
        display_name: "Nocturne".into(),
        website: "https://nocturne.example/sms".into(),
        vertical: "technology".into(),
        country: "US".into(),
    }
}

pub fn campaign() -> Campaign {
    Campaign {
        use_case: "account_notification".into(),
        description: "Account alerts for Nocturne members: export ready, sign-in from a new device."
            .into(),
        samples: vec![
            "Nocturne: your export is ready. Reply HELP for help, STOP to opt out.".into(),
            "Nocturne: new sign-in from a new device. Reply STOP to opt out.".into(),
        ],
        consent: "By entering your number you agree to receive account alerts from Nocturne. \
                  Msg frequency varies. Msg & data rates may apply. Reply HELP for help, STOP to cancel."
            .into(),
        opt_out_reply: "Nocturne: you are unsubscribed and will receive no more messages.".into(),
        help_reply: "Nocturne alerts: help at support@nocturne.example. Reply STOP to cancel."
            .into(),
    }
}

/// Audit rows `action data` as the sink saw them.
pub type Seen = Arc<Mutex<Vec<String>>>;

/// The wizard over `rig` with `fake` (None = not wired) and an audit sink.
pub fn a2p(rig: &Rig, fake: Option<Arc<FakeA2p>>) -> (A2p, Seen) {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        s.lock().unwrap().push(format!("{} {}", e.action, e.data));
        Ok(())
    });
    let c = rig.clock.clone();
    let p = fake.map(|f| f as Arc<dyn lilith_plugin_sms::A2pProvider>);
    let w = A2p::new(
        rig.walled().with_audit(sink),
        p,
        Arc::new(rig.ledger.clone()),
        config(),
        Prices::builtin(),
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    (w, seen)
}

/// A month cap on the live A2P scope (fixture row).
pub fn fund_live(rig: &Rig, micros: u64) {
    let sql = format!(
        "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
         VALUES ('sms:a2p', 'month', {micros}, 0, 'fixture')"
    );
    rig.store.write(|t| t.execute(&sql, [])).unwrap();
}
