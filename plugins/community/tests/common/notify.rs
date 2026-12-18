//! Notify rig: the moderation rig (live roles, real audit chain) with comments on at
//! the Nocturne root, wrapped in `Notify`; plus a fake digest sink that records sends
//! and can be told to fail.

use std::sync::{Arc, Mutex};

use lilith_plugin_community::{DigestSink, Notification, Notify};

use super::moderation::{modrig, ModRig};

pub struct NotifyRig {
    pub n: Notify,
    pub m: ModRig,
}

/// Comments on at the root; `sink` wired when given (None = mail absent).
pub fn nrig(name: &str, sink: Option<Arc<FakeSink>>) -> NotifyRig {
    let m = modrig(name);
    m.c.set_comments("nocturne", true).unwrap();
    let n = Notify::new(m.c.clone());
    let n = match sink {
        Some(s) => n.with_digest(s),
        None => n,
    };
    NotifyRig { n, m }
}

/// Records every digest send: (member, notification ids).
#[derive(Default)]
pub struct FakeSink {
    pub sent: Mutex<Vec<(String, Vec<String>)>>,
    pub fail: Mutex<bool>,
}

impl FakeSink {
    pub fn sends(&self) -> Vec<(String, Vec<String>)> {
        self.sent.lock().unwrap().clone()
    }
}

impl DigestSink for FakeSink {
    fn send(&self, member: &str, items: &[Notification]) -> Result<(), String> {
        if *self.fail.lock().unwrap() {
            return Err("sink down".into());
        }
        let ids = items.iter().map(|n| n.id.clone()).collect();
        self.sent.lock().unwrap().push((member.into(), ids));
        Ok(())
    }
}
