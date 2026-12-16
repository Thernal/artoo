//! The time the app tells times by ("3 h ago", Today, a fetch's "2 min ago"): the system's, or under the `snapshot`
//! feature `ARTOO_SNAPSHOT_NOW=<unix seconds>`, so a picture of a fixture reads the same on any day (the snapshot
//! gallery, its own repository beside this one). Timers, deadlines and stamps written to disk keep the system's clock.

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Now, in seconds since the epoch.
pub fn now() -> i64 {
    if let Some(at) = pinned() {
        return at;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Now, in the local time zone.
pub fn local() -> chrono::DateTime<chrono::Local> {
    match pinned().and_then(|at| chrono::DateTime::from_timestamp(at, 0)) {
        Some(at) => at.with_timezone(&chrono::Local),
        None => chrono::Local::now(),
    }
}

/// The snapshot's own now, when it sets one.
fn pinned() -> Option<i64> {
    if !cfg!(feature = "snapshot") {
        return None;
    }
    static AT: OnceLock<Option<i64>> = OnceLock::new();
    *AT.get_or_init(|| std::env::var("ARTOO_SNAPSHOT_NOW").ok()?.parse().ok())
}
