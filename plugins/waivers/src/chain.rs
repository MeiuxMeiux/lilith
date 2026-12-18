//! The evidence chain: every publish, sign, revoke, attest and verify appends one row
//! holding the SHA-256 of the source row's canonical text and the previous row's hash.
//! [`verify`] walks it, re-reads every source row, and names the first broken link.

use lilith_store::{params, Conn, Result};
use sha2::{Digest, Sha256};

pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The canonical text of one source row (every column, `quote()`d), by kind.
fn body_sql(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "publish" => {
            "SELECT quote(doc)||'|'||n||'|'||quote(body_md)||'|'||sha256||'|'||published_ms
            ||'|'||quote(valid_days)||'|'||quote(season_end_ms)||'|'||quote(by_user)
            FROM waivers_versions WHERE doc||'#'||n = ?1"
        }
        "sign" => {
            "SELECT quote(id)||'|'||quote(doc)||'|'||n||'|'||quote(signer_user)||'|'
            ||quote(dependent_id)||'|'||quote(typed_name)||'|'||quote(sig_path)||'|'||ip_hash
            ||'|'||ua_hash||'|'||signed_ms||'|'||expires_ms||'|'||quote(pdf_key)||'|'||pdf_sha256
            ||'|'||quote(initials) FROM waivers_signatures WHERE id = ?1"
        }
        "draft" => {
            "SELECT quote(doc)||'|'||n||'|'||quote(body_md)||'|'||sha256||'|'||quote(valid_days)
            ||'|'||quote(season_end_ms)||'|'||quote(by_user)||'|'||created_ms
            FROM waivers_drafts WHERE doc||'#'||n = ?1"
        }
        "revoke" => {
            "SELECT quote(signature)||'|'||quote(by_user)||'|'||quote(reason)||'|'||at_ms
            FROM waivers_revocations WHERE signature = ?1"
        }
        "attest" => {
            "SELECT quote(id)||'|'||quote(dependent_id)||'|'||quote(kind)||'|'
            ||quote(field_value)||'|'||quote(attested_by)||'|'||at_ms
            FROM waivers_attestations WHERE id = ?1"
        }
        "verify" => {
            "SELECT quote(attestation)||'|'||quote(verified_by)||'|'||at_ms
            FROM waivers_verifications WHERE attestation = ?1"
        }
        _ => return None,
    })
}

fn body_hash(c: &Conn<'_>, kind: &str, rf: &str) -> Result<Option<String>> {
    let Some(sql) = body_sql(kind) else {
        return Ok(None);
    };
    let row: Option<(String,)> = c.opt(sql, [rf])?;
    Ok(row.map(|(b,)| sha(b.as_bytes())))
}

fn link(prev: &str, kind: &str, rf: &str, body: &str, at: i64) -> String {
    sha(format!("{prev}\n{kind}\n{rf}\n{body}\n{at}").as_bytes())
}

/// Append the row just written (`kind`, `rf`) to the chain, inside the caller's tx.
pub fn append(c: &Conn<'_>, kind: &str, rf: &str, at: i64) -> Result<String> {
    let body = body_hash(c, kind, rf)?.ok_or(lilith_store::Error::NotFound)?;
    let prev: Option<(String,)> = c.opt(
        "SELECT hash FROM waivers_evidence ORDER BY seq DESC LIMIT 1",
        [],
    )?;
    let prev = prev.map_or_else(|| GENESIS.to_string(), |(h,)| h);
    let hash = link(&prev, kind, rf, &body, at);
    c.execute(
        "INSERT INTO waivers_evidence (kind, ref, body_sha256, at_ms, prev, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![kind, rf, body, at, prev, hash],
    )?;
    Ok(hash)
}

/// Walk the chain: `Ok(None)` when every link and source row checks out, else the
/// first broken `seq`.
pub fn verify(c: &Conn<'_>) -> Result<Option<i64>> {
    type Ev = (i64, (String, String, String), (i64, String, String));
    let rows: Vec<(i64, String, String, String)> = c.all(
        "SELECT seq, kind, ref, body_sha256 FROM waivers_evidence ORDER BY seq",
        [],
    )?;
    let tails: Vec<(i64, i64, String, String)> = c.all(
        "SELECT seq, at_ms, prev, hash FROM waivers_evidence ORDER BY seq",
        [],
    )?;
    let evs: Vec<Ev> = rows
        .into_iter()
        .zip(tails)
        .map(|((s, k, r, b), (_, at, p, h))| (s, (k, r, b), (at, p, h)))
        .collect();
    let mut prev = GENESIS.to_string();
    for (seq, (kind, rf, body), (at, p, hash)) in evs {
        let now = body_hash(c, &kind, &rf)?;
        let ok =
            p == prev && now.as_deref() == Some(&body) && link(&p, &kind, &rf, &body, at) == hash;
        if !ok {
            return Ok(Some(seq));
        }
        prev = hash;
    }
    Ok(None)
}

/// The install's random salt for ip/ua hashes (made on first use, never shown).
pub fn salt(c: &Conn<'_>) -> Result<String> {
    if let Some((s,)) = c.opt::<(String,)>("SELECT salt FROM waivers_salt WHERE id = 1", [])? {
        return Ok(s);
    }
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| lilith_store::Error::Refused(format!("salt: {e}")))?;
    let s = hex(&b);
    c.execute("INSERT INTO waivers_salt (id, salt) VALUES (1, ?1)", [&s])?;
    Ok(s)
}

/// `sha256(salt | label | value)`: never the raw ip or user agent.
pub fn salted(salt: &str, label: &str, value: &str) -> String {
    sha(format!("{salt}|{label}|{value}").as_bytes())
}
