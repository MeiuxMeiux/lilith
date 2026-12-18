//! The google connection row and the event map (own `calendar_google*` tables).

use crate::error::Result;
use crate::store::Calendar;

/// The one connection row (defaults when never started).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Conf {
    pub client_id: String,
    pub refresh_name: String,
    pub calendar_id: String,
    pub testing: bool,
    pub connected_ms: i64,
    pub access_until_ms: i64,
    pub last_error: String,
}

/// One remote event row: (event_id, start_ms, end_ms, state).
pub(crate) type EventRow = (String, i64, i64, String);

impl Calendar {
    pub(crate) fn g_conf(&self) -> Result<Conf> {
        let a = "SELECT client_id, refresh_name, calendar_id FROM calendar_google WHERE id = 1";
        let b = "SELECT testing, connected_ms, access_until_ms, last_error FROM calendar_google
            WHERE id = 1";
        type A = (String, String, String);
        type B = (i64, i64, i64, String);
        let (x, y) = self
            .store
            .read(|t| Ok((t.opt::<A>(a, [])?, t.opt::<B>(b, [])?)))?;
        Ok(match (x, y) {
            (Some(x), Some(y)) => Conf {
                client_id: x.0,
                refresh_name: x.1,
                calendar_id: x.2,
                testing: y.0 != 0,
                connected_ms: y.1,
                access_until_ms: y.2,
                last_error: y.3,
            },
            _ => Conf::default(),
        })
    }

    /// Set one column of the connection row (`col` is always a literal from this crate).
    pub(crate) fn g_set(&self, col: &'static str, v: impl rusqlite_value::V) -> Result<()> {
        let sql = format!(
            "INSERT INTO calendar_google (id, {col}, updated_ms) VALUES (1, ?1, ?2)
             ON CONFLICT (id) DO UPDATE SET {col} = ?1, updated_ms = ?2"
        );
        let now = self.now();
        match v.into_v() {
            rusqlite_value::Val::I(i) => self.store.write(|t| t.execute(&sql, (i, now)))?,
            rusqlite_value::Val::S(s) => self.store.write(|t| t.execute(&sql, (s, now)))?,
        };
        Ok(())
    }

    /// Note a failure for the connect screen ('' clears it).
    pub(crate) fn g_error(&self, e: &str) -> Result<()> {
        self.g_set("last_error", e.to_string())
    }

    pub(crate) fn g_event(&self, uid: &str) -> Result<Option<EventRow>> {
        let sql = "SELECT event_id, start_ms, end_ms, state FROM calendar_google_events
            WHERE uid = ?1";
        Ok(self.store.read(|t| t.opt::<EventRow>(sql, [uid]))?)
    }

    pub(crate) fn g_uid_of(&self, event_id: &str) -> Result<Option<String>> {
        let sql = "SELECT uid FROM calendar_google_events WHERE event_id = ?1";
        let row = self.store.read(|t| t.opt::<(String,)>(sql, [event_id]))?;
        Ok(row.map(|r| r.0))
    }

    /// Record an event's state (and the span it was written with).
    pub(crate) fn g_mark(&self, uid: &str, span: (i64, i64), state: &str, err: &str) -> Result<()> {
        let sql = "INSERT INTO calendar_google_events
            (uid, event_id, start_ms, end_ms, state, error, updated_ms)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (uid) DO UPDATE SET
            start_ms = ?3, end_ms = ?4, state = ?5, error = ?6, updated_ms = ?7";
        let id = super::event_id(uid);
        let args = (uid, id, span.0, span.1, state, err, self.now());
        self.store.write(|t| t.execute(sql, args))?;
        Ok(())
    }

    /// Rows that may exist remotely: (uid, start_ms, end_ms, state).
    pub(crate) fn g_live(&self) -> Result<Vec<(String, i64, i64, String)>> {
        let sql = "SELECT uid, start_ms, end_ms, state FROM calendar_google_events
            WHERE state IN ('maybe', 'synced') ORDER BY uid";
        Ok(self.store.read(|t| t.all(sql, []))?)
    }
}

/// Tiny bridge so [`Calendar::g_set`] takes text or numbers.
pub(crate) mod rusqlite_value {
    pub enum Val {
        I(i64),
        S(String),
    }
    pub trait V {
        fn into_v(self) -> Val;
    }
    impl V for i64 {
        fn into_v(self) -> Val {
            Val::I(self)
        }
    }
    impl V for String {
        fn into_v(self) -> Val {
            Val::S(self)
        }
    }
}
