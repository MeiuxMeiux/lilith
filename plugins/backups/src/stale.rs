//! Noah's input to the "no good backup in N hours" alarm (W8-02): the age of the newest
//! good run. Good = status 'ok' (written only after the upload returned success). The
//! host passes this to `lilith_heimdall::backup_alarm` on its schedule; a failed or
//! still-running attempt never counts, and no rows at all is `None` (alarm).

use lilith_store::Store;

use crate::Result;

/// Age in ms of the newest `ok` backup run at `now_ms` (`None`: never a good one).
pub fn last_good_age_ms(store: &Store, now_ms: u64) -> Result<Option<u64>> {
    let row: Option<(i64,)> = store.read(|c| {
        c.opt(
            "SELECT COALESCE(finished_at, started_at) FROM backups_runs
             WHERE status = 'ok' ORDER BY started_at DESC LIMIT 1",
            [],
        )
    })?;
    Ok(row.map(|(t,)| now_ms.saturating_sub(u64::try_from(t).unwrap_or(0))))
}
