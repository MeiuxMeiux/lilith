//! Server-side challenges: issued with a 5-minute expiry, consumed on first use.

use lilith_store::{Conn, Store, Ulid};
use serde::{de::DeserializeOwned, Serialize};

use super::{Error, Result, CHALLENGE_TTL_MS};

/// Which ceremony a challenge belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Register,
    SignIn,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Register => "register",
            Kind::SignIn => "sign_in",
        }
    }
}

pub(super) fn to_json<T: Serialize>(v: &T) -> Result<serde_json::Value> {
    serde_json::to_value(v).map_err(|e| Error::State(e.to_string()))
}

/// Who a register challenge's passkey is established by, and what it reserves.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Origin<'a> {
    pub by: Option<&'a str>,
    pub bound: Option<&'a str>,
}

/// Store a ceremony state; returns the challenge id the caller hands back on finish.
/// Refuses ([`Error::Reserved`]) while another live challenge holds the same `bound`.
pub(super) fn issue(
    c: &Conn<'_>,
    kind: Kind,
    user: Option<Ulid>,
    state: &serde_json::Value,
    now: i64,
    o: Origin<'_>,
) -> Result<Ulid> {
    if let Some(b) = o.bound {
        let sql = "SELECT EXISTS (SELECT 1 FROM webauthn_challenges WHERE bound_to = ?1
                   AND consumed_ms IS NULL AND expires_ms > ?2)";
        if c.one::<(bool,)>(sql, (b, now))?.0 {
            return Err(Error::Reserved);
        }
    }
    let id = Ulid::new();
    c.execute(
        "INSERT INTO webauthn_challenges (id, kind, user_id, state, created_ms, expires_ms,
         established_by, bound_to) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            id,
            kind.as_str(),
            user,
            state.to_string(),
            now,
            now + CHALLENGE_TTL_MS,
            o.by,
            o.bound,
        ),
    )?;
    Ok(id)
}

/// Consume challenge `id` in its own committed transaction, then judge it.
/// The row is burned even when it turns out expired or for the wrong ceremony.
pub(super) fn take<T: DeserializeOwned>(
    store: &Store,
    id: Ulid,
    kind: Kind,
    now: i64,
) -> Result<(Option<Ulid>, T)> {
    type Row = (String, Option<Ulid>, String, i64);
    let row: Option<Row> = store.write(|c| {
        let row: Option<Row> = c.opt(
            "SELECT kind, user_id, state, expires_ms FROM webauthn_challenges
             WHERE id = ?1 AND consumed_ms IS NULL",
            [id],
        )?;
        if row.is_some() {
            c.execute(
                "UPDATE webauthn_challenges SET consumed_ms = ?2, state = '', issued_to = NULL
                 WHERE id = ?1",
                (id, now),
            )?;
        }
        Ok(row)
    })?;
    let Some((k, user, state, expires)) = row else {
        let known: Option<(Ulid,)> =
            store.read(|c| c.opt("SELECT id FROM webauthn_challenges WHERE id = ?1", [id]))?;
        return Err(match known {
            Some(_) => Error::ChallengeUsed,
            None => Error::UnknownChallenge,
        });
    };
    if k != kind.as_str() {
        return Err(Error::WrongCeremony);
    }
    if now >= expires {
        return Err(Error::ChallengeExpired);
    }
    let state = serde_json::from_str(&state).map_err(|e| Error::State(e.to_string()))?;
    Ok((user, state))
}
