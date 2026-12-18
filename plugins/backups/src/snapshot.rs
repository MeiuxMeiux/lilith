//! Online snapshot: the SQLite backup API copies the live database into a NEW file
//! inside a fresh temp directory. The live file is opened read-only and never written.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};

use crate::{Error, Result};

const BUSY_RETRIES: u32 = 200;

/// Copy `live` into `dir/snapshot` and return that path. All pages are copied in one
/// step under a single read transaction, so concurrent writers (WAL) keep going and
/// the copy cannot be restarted forever by them.
pub(crate) fn take(live: &Path, dir: &Path) -> Result<PathBuf> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let src = Connection::open_with_flags(live, flags)?;
    src.busy_timeout(Duration::from_secs(10))?;
    let target = dir.join("snapshot");
    let mut dst = Connection::open(&target)?;
    {
        let backup = Backup::new(&src, &mut dst)?;
        let mut tries = 0;
        // -1 = every remaining page in one step; Busy/Locked only means "try again".
        while backup.step(-1)? != StepResult::Done {
            tries += 1;
            if tries > BUSY_RETRIES {
                return Err(Error::Busy);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    drop(dst);
    Ok(target)
}
