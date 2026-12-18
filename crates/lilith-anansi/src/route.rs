//! One guarded route's live state: its policy, the kernel token and PoW issuers, and the
//! IP, subnet and global buckets. Steps 2 to 5 live here.

use crate::{client::subnet_of, Bucket, Policy};
use lilith_kernel::limits::{Buckets, Clock, FormGuard, Hashed, Limit, Pow, Salt};
use std::{
    net::IpAddr,
    sync::{Arc, Mutex},
};

/// Hidden values to render into a guarded form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    /// Signed time token (policy `token_field`).
    pub time: String,
    /// Single-use nonce (policy `nonce_field`).
    pub nonce: String,
    /// PoW challenge (policy `pow_field`) when PoW is on.
    pub pow: Option<String>,
}

pub(crate) struct Route {
    pub(crate) policy: Policy,
    form: FormGuard,
    nonce: Pow,
    pow: Option<Pow>,
    ip: Mutex<Buckets>,
    subnet: Mutex<Buckets>,
    global: Mutex<Buckets>,
}

fn limit(b: Bucket) -> Limit {
    Limit {
        burst: b.burst,
        per_sec: b.per_sec,
    }
}

impl Route {
    pub(crate) fn new(p: &Policy, salt: &Salt, clock: &Arc<dyn Clock>) -> Self {
        let (s, c, r) = (salt.clone(), clock.clone(), p.rate);
        Self {
            form: FormGuard::new(s.clone(), c.clone(), p.min_ms, p.max_ms),
            // A 0-bit challenge is a MAC'd, expiring, single-use nonce.
            nonce: Pow::new(s.clone(), c.clone(), 0, p.max_ms, p.max_live),
            pow: (p.pow_bits > 0).then(|| Pow::new(s, c, p.pow_bits, p.max_ms, p.max_live)),
            ip: Mutex::new(Buckets::new(limit(r.ip), r.max_keys)),
            subnet: Mutex::new(Buckets::new(limit(r.subnet), r.max_keys)),
            global: Mutex::new(Buckets::new(limit(r.global), 1)),
            policy: p.clone(),
        }
    }

    pub(crate) fn issue(&self) -> Tokens {
        Tokens {
            time: self.form.issue(),
            nonce: self.nonce.issue(),
            pow: self.pow.as_ref().map(Pow::issue),
        }
    }

    /// Steps 2 to 4: true when a trap fired (honeypot, time token, nonce, PoW).
    pub(crate) fn trapped(&self, get: impl Fn(&str) -> String) -> bool {
        let p = &self.policy;
        // 2. honeypot. 3. signed time token, then the single-use nonce.
        if !get(&p.honeypot).is_empty()
            || self.form.check(&get(&p.token_field), "").is_err()
            || self.nonce.verify(&get(&p.nonce_field), "0").is_err()
        {
            return true;
        }
        // 4. proof of work (off, or N bits).
        self.pow.as_ref().is_some_and(|pow| {
            pow.verify(&get(&p.pow_field), &get(&p.pow_solution_field))
                .is_err()
        })
    }

    /// Step 5: the guest first, then its subnet, then everyone, so a guest at its cap
    /// spends nothing from the shared pool. `Err(ms)` until the next free token.
    pub(crate) fn rate(
        &self,
        salt: &Salt,
        global: Hashed,
        client: IpAddr,
        now: u64,
    ) -> Result<(), u64> {
        let steps = [
            (&self.ip, salt.hash_ip(client)),
            (&self.subnet, salt.hash_ip(subnet_of(client))),
            (&self.global, global),
        ];
        for (b, key) in steps {
            b.lock().map_or(Err(1000), |mut g| g.take(key, now))?;
        }
        Ok(())
    }

    /// Names of the fields Anansi itself owns (never scored).
    pub(crate) fn own_field(&self, name: &str) -> bool {
        let p = &self.policy;
        [
            &p.honeypot,
            &p.token_field,
            &p.nonce_field,
            &p.pow_field,
            &p.pow_solution_field,
        ]
        .iter()
        .any(|f| f.as_str() == name)
    }
}
