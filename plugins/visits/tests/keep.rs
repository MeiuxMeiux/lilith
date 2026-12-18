//! Retention: 400 days by default, owner-set within bounds (audited), swept daily.

use crate::common;

use common::api::{call, seed};
use common::{rig, DAY, NOON};

#[test]
fn retention_defaults_to_400_days_clamps_and_sweeps() {
    let r = rig("visits_keep");
    assert_eq!(r.tally.retention().unwrap(), 400);
    seed(&r);
    let (_, v) = call(&r, "POST", "/api/retention?days=1", "s=owner;up");
    assert_eq!(v["retention_days"], 30);
    r.set(NOON + 30 * DAY);
    assert_eq!(
        r.tally.sweep().unwrap(),
        3,
        "the day 31 back goes: its 2 daily rows and its uniques row"
    );
    assert_eq!(
        r.audit.lock().unwrap().len(),
        1,
        "the setting change is audited"
    );
}
