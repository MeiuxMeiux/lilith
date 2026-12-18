//! Provider states. Stored as insert-only revisions in `sms_state`; no row means `off`.

use lilith_store::Conn;

/// Where the provider stands. Default `off`: nothing reaches a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    NotSetUp,
    Untested,
    Ok,
    Degraded,
    Down,
    #[default]
    Off,
    /// Budget exhausted: like `off`, no provider call.
    Capped,
}

const ALL: [State; 7] = [
    State::NotSetUp,
    State::Untested,
    State::Ok,
    State::Degraded,
    State::Down,
    State::Off,
    State::Capped,
];

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::NotSetUp => "not_set_up",
            State::Untested => "untested",
            State::Ok => "ok",
            State::Degraded => "degraded",
            State::Down => "down",
            State::Off => "off",
            State::Capped => "capped",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        ALL.into_iter().find(|st| st.as_str() == s)
    }
    /// States that may hold a provider handle (a test send in `untested`, probes in
    /// `degraded`). `off`, `capped`, `down` and `not_set_up` never do.
    pub fn is_live(self) -> bool {
        matches!(self, State::Ok | State::Degraded | State::Untested)
    }
}

/// The newest revision, or `off`. An unknown stored value reads as `off` (fail closed).
pub(crate) fn current(t: &Conn<'_>) -> lilith_store::Result<State> {
    let row: Option<(String,)> =
        t.opt("SELECT state FROM sms_state ORDER BY seq DESC LIMIT 1", [])?;
    Ok(row.and_then(|r| State::parse(&r.0)).unwrap_or_default())
}

/// Append a revision.
pub(crate) fn set(
    t: &Conn<'_>,
    s: State,
    reason: &str,
    by: &str,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO sms_state (state, reason, set_ms, set_by) VALUES (?1, ?2, ?3, ?4)",
        (s.as_str(), reason, now, by),
    )?;
    Ok(())
}
