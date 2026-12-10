//! Switches of the reprises from VODKA (skuza-oss/vodka, GPL-3.0-or-later)
//! that can change while the title runs: each has its variable, read at
//! start, and its key in the `LARP_AMBIENT_LIVE` file (`crate::ambient`),
//! read again whenever the file changes. To compare with and without in
//! one session, without a restart.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Starts the `LARP_AMBIENT_LIVE` reader if it is not running yet (it
/// starts with the first draws otherwise).
pub fn watch() {
    crate::ambient::watch();
}

/// One `key=value` line of the live file that the stand-in did not take.
pub(crate) fn set_live(key: &str, value: &str) {
    match key {
        "fencewait" => {
            let on = value != "0";
            crate::fence::title_wait_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "title fence wait on the value (WaitOnAddress): updated live");
        }
        "byteviews" => {
            let on = value != "0";
            byte_views_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "a list's single views made again for the same record: reused, updated live");
        }
        _ => {}
    }
}

fn byte_views_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    ON.get_or_init(|| AtomicBool::new(!std::env::var("GTX10_BYTE_VIEWS").is_ok_and(|v| v.trim() == "0")))
}

/// Whether a list reuses the single view slot it made for a record it
/// names again (`crate::draw`'s `view_entry`; VODKA 0.5.0's `byte_views`
/// cache): on unless `GTX10_BYTE_VIEWS=0`, or `byteviews=0` live.
pub(crate) fn byte_views_on() -> bool {
    byte_views_cell().load(Ordering::Relaxed)
}
