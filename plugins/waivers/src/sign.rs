//! Signing and revoking (reads of a signed copy: [`crate::read`]). The PDF is rendered and stored (content-addressed, never
//! rewritten) before the signature row, which names its key and hash.

use lilith_store::{params, Ulid};
use serde_json::json;

use crate::chain;
use crate::copy::{self, Copy};
use crate::docs::{ev, version};
use crate::model::{text, Error, Expiry, Result, SignIn, Signed, DAY_MS, MAX_FIELD, MAX_NAME};
use crate::Waivers;

const ACTIVE: &str = "SELECT s.id FROM waivers_signatures s
    WHERE s.doc = ?1 AND s.n = ?2 AND s.dependent_id = ?3 AND s.signer_user = ?4
      AND NOT EXISTS (SELECT 1 FROM waivers_revocations r WHERE r.signature = s.id)";

impl Waivers {
    /// Sign version `n` of a document for a dependent. One live signature per
    /// (version, dependent, signer); a revoked one may be signed again.
    pub fn sign(&self, s: &SignIn<'_>) -> Result<Signed> {
        let name = text(s.typed_name, MAX_NAME, "bad_name")?;
        let dep = text(s.dependent, MAX_FIELD, "bad_dependent")?;
        crate::path::parse(s.sig_path)?;
        let now = self.now();
        let (v, salt) = self
            .db
            .write(|c| Ok((version(c, s.slug, Some(s.n), now), chain::salt(c)?)))?;
        let v = v?;
        let initials = crate::clauses::check(&v.body_md, s.initials)?;
        let marks: serde_json::Map<String, serde_json::Value> = initials
            .iter()
            .map(|(k, i)| (k.clone(), i.as_str().into()))
            .collect();
        let marks = serde_json::Value::Object(marks).to_string();
        let expires_ms = match v.expiry {
            Expiry::Days(d) => now + d * DAY_MS,
            Expiry::SeasonEnd(e) => e,
        };
        if expires_ms <= now {
            return Err(Error::Expired);
        }
        let id = Ulid::new().to_string();
        let (ip_hash, ua_hash) = (
            chain::salted(&salt, "ip", s.ip),
            chain::salted(&salt, "ua", s.ua),
        );
        let pdf = copy::render(&Copy {
            id: &id,
            version: &v,
            signer: s.signer,
            dependent: &dep,
            typed_name: &name,
            sig_path: s.sig_path,
            initials: &initials,
            signed_ms: now,
            expires_ms,
            ip_hash: &ip_hash,
            ua_hash: &ua_hash,
        });
        let pdf_sha256 = chain::sha(&pdf);
        let (key, _) = self
            .objects
            .put_content("waivers", &pdf)
            .map_err(|e| Error::Objects(e.to_string()))?;
        let pdf_key = key.as_str().to_string();
        self.db.write_audited(|c| {
            if c.opt::<(String,)>(ACTIVE, params![v.doc, v.n, dep, s.signer])?
                .is_some()
            {
                return Ok((Err(Error::Exists), None));
            }
            c.execute(
                "INSERT INTO waivers_signatures (id, doc, n, signer_user, dependent_id, typed_name,
                 sig_path, ip_hash, ua_hash, signed_ms, expires_ms, pdf_key, pdf_sha256, initials)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    id, v.doc, v.n, s.signer, dep, name, s.sig_path, ip_hash, ua_hash, now,
                    expires_ms, pdf_key, pdf_sha256, marks
                ],
            )?;
            chain::append(c, "sign", &id, now)?;
            let data =
                json!({ "slug": v.slug, "n": v.n, "dependent": dep, "pdf_sha256": pdf_sha256 });
            let out = Signed {
                id: id.clone(),
                n: v.n,
                signed_ms: now,
                expires_ms,
                pdf_key: pdf_key.clone(),
                pdf_sha256: pdf_sha256.clone(),
            };
            Ok((
                Ok(out),
                Some(ev(s.signer, "waivers.sign", &id, data.to_string())),
            ))
        })?
    }

    /// Revoke a signature (insert-only revocation row; the signature row stays).
    pub fn revoke(&self, by: &str, sig: &str, reason: &str) -> Result<()> {
        let reason = text(reason, MAX_FIELD, "bad_reason")?;
        let now = self.now();
        self.db.write_audited(|c| {
            if c.opt::<(String,)>("SELECT id FROM waivers_signatures WHERE id = ?1", [sig])?.is_none() {
                return Ok((Err(Error::Unknown), None));
            }
            if c.opt::<(String,)>("SELECT signature FROM waivers_revocations WHERE signature = ?1", [sig])?.is_some() {
                return Ok((Err(Error::Revoked), None));
            }
            c.execute(
                "INSERT INTO waivers_revocations (signature, by_user, reason, at_ms) VALUES (?1, ?2, ?3, ?4)",
                params![sig, by, reason, now],
            )?;
            chain::append(c, "revoke", sig, now)?;
            let data = json!({ "reason": reason }).to_string();
            Ok((Ok(()), Some(ev(by, "waivers.revoke", sig, data))))
        })?
    }
}
