//! Switches of the reprises from VODKA (skuza-oss/vodka, GPL-3.0-or-later)
//! and from other forks of larp that can change while the title runs: each has its variable, read at
//! start, and its key in the `LARP_AMBIENT_LIVE` file (`crate::ambient`),
//! read again whenever the file changes. To compare with and without in
//! one session, without a restart.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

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
        "xmapool" => {
            let on = value != "0";
            xma_pool_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "XMA voices' buffers reused: updated live");
        }
        "xmaprio" => match value.parse::<i32>() {
            Ok(p) => {
                XMA_PRIORITY.store(p.clamp(-2, 2), Ordering::Relaxed);
                tracing::info!(priority = p.clamp(-2, 2), "XMA decoder priority: updated live");
            }
            Err(_) => tracing::warn!(key, value, "not a priority from -2 to 2, not used"),
        },
        "xmalead" | "xmahold" => {
            let Ok(ms) = value.parse::<u32>() else {
                tracing::warn!(key, value, "not a number of milliseconds, not used");
                return;
            };
            let (cell, most) = if key == "xmalead" { (xma_lead_cell(), LEAD_MOST) } else { (xma_hold_cell(), HOLD_MOST) };
            cell.store(ms.min(most), Ordering::Relaxed);
            tracing::info!(key, ms = ms.min(most), "XMA decoding: updated live");
        }
        "bgcut" => crate::background::live(value != "0"),
        "mipsonce" => {
            let on = value != "0";
            mips_trim_once_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "mips store checked once a title frame instead of once a submission: updated live");
        }
        "scratchreuse" => {
            let on = value != "0";
            scratch_reuse_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "a draw's table views and kinds in buffers kept from one draw to the next: updated live");
        }
        "splitlate" => {
            let on = value != "0";
            split_late_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "large late submissions split into closed groups sent one after the other: updated live");
        }
        "onelockbind" => {
            let on = value != "0";
            one_lock_bind_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "a bound pipeline and its root signature kept under one lock: updated live");
        }
        "tilesbarrier" => {
            let on = value != "0";
            tiles_barrier_cell().store(on, Ordering::Relaxed);
            tracing::info!(on, "global UAV barriers around tiled_lighting:CS_MaterialTilesInitial: updated live");
        }
        _ => {}
    }
}

fn xma_pool_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    ON.get_or_init(|| AtomicBool::new(!std::env::var("LARP_XMA_POOL").is_ok_and(|v| v.trim() == "0")))
}

/// Whether a disabled XMA voice's buffers go to the next voice enabled
/// (`larp_hle`'s audio): on unless `LARP_XMA_POOL=0`, or `xmapool=0` live.
pub fn xma_pool_on() -> bool {
    xma_pool_cell().load(Ordering::Relaxed)
}

/// The XMA decoder's priority asked live (`xmaprio=`), -2 to 2; none
/// (`i32::MIN`) until a line gives one.
static XMA_PRIORITY: AtomicI32 = AtomicI32::new(i32::MIN);

/// The XMA decoder thread's priority given by `xmaprio=` in the live file,
/// if a line gave one (`larp_hle`'s audio; at start `LARP_XMA_PRIORITY`).
pub fn xma_priority() -> Option<i32> {
    Some(XMA_PRIORITY.load(Ordering::Relaxed)).filter(|&p| p != i32::MIN)
}

const LEAD_MOST: u32 = 500;
const HOLD_MOST: u32 = 1000;

fn millis_cell(cell: &'static OnceLock<AtomicU32>, var: &str, default: u32, most: u32) -> &'static AtomicU32 {
    cell.get_or_init(|| {
        let ms = std::env::var(var).ok().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(default);
        AtomicU32::new(ms.min(most))
    })
}

fn xma_lead_cell() -> &'static AtomicU32 {
    static CELL: OnceLock<AtomicU32> = OnceLock::new();
    millis_cell(&CELL, "LARP_XMA_LEAD_MS", 60, LEAD_MOST)
}

fn xma_hold_cell() -> &'static AtomicU32 {
    static CELL: OnceLock<AtomicU32> = OnceLock::new();
    millis_cell(&CELL, "LARP_XMA_HOLD_MS", 50, HOLD_MOST)
}

/// How far each XMA voice is decoded ahead of its ring, in milliseconds
/// (`larp_hle`'s audio): `LARP_XMA_LEAD_MS`, or `xmalead=` live; 60 by
/// default, as VODKA; 0 off.
pub fn xma_lead_ms() -> u32 {
    xma_lead_cell().load(Ordering::Relaxed)
}

/// How long an XMA voice whose inputs ran dry keeps its decoder for a
/// refill before it ends, in milliseconds: `LARP_XMA_HOLD_MS`, or
/// `xmahold=` live; 50 by default, as VODKA; 0 off.
pub fn xma_hold_ms() -> u32 {
    xma_hold_cell().load(Ordering::Relaxed)
}

/// Sets the XMA lead and hold, in milliseconds, as `xmalead=` and
/// `xmahold=` would; returns the previous pair (for tests that need the
/// decoding as larp 1.3.0 had it, without the lead).
pub fn set_xma_lead_hold(lead_ms: u32, hold_ms: u32) -> (u32, u32) {
    let lead = xma_lead_cell().swap(lead_ms.min(LEAD_MOST), Ordering::Relaxed);
    let hold = xma_hold_cell().swap(hold_ms.min(HOLD_MOST), Ordering::Relaxed);
    (lead, hold)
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

fn tiles_barrier_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    ON.get_or_init(|| AtomicBool::new(larp_core::switch::on("LARP_TILES_BARRIER")))
}

/// Whether the dispatches of `tiled_lighting:CS_MaterialTilesInitial` get a
/// global UAV barrier before and after (`crate::pipeline::host::TILES_INITIAL`,
/// larpcity/larp PR #4576): off unless `LARP_TILES_BARRIER=1`, or
/// `tilesbarrier=1` live.
pub(crate) fn tiles_barrier_on() -> bool {
    tiles_barrier_cell().load(Ordering::Relaxed)
}

/// A reprise's switch that is off unless its variable is an on word
/// (`larp_core::switch::on`), read at its first use, which the log says
/// with `what`.
fn off_by_default(cell: &'static OnceLock<AtomicBool>, var: &str, what: &str) -> &'static AtomicBool {
    cell.get_or_init(|| {
        let on = larp_core::switch::on(var);
        tracing::info!(on, "{what} ({var}; off by default)");
        AtomicBool::new(on)
    })
}

fn mips_trim_once_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    off_by_default(&ON, "LARP_MIPS_TRIM_ONCE", "mips store checked once a title frame instead of once a submission")
}

/// Whether the mips store looks at the card's memory only at the first
/// submission of a title frame (`crate::mips::submission`, larpcity/larp
/// PR #3035): off unless `LARP_MIPS_TRIM_ONCE=1`, or `mipsonce=1` live.
pub(crate) fn mips_trim_once() -> bool {
    mips_trim_once_cell().load(Ordering::Relaxed)
}

fn scratch_reuse_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    off_by_default(&ON, "LARP_SCRATCH_REUSE", "a draw's table views and kinds in buffers kept from one draw to the next")
}

/// Whether `crate::draw`'s `stage_lists` keeps the buffers of a table's
/// views and their kinds from one table and one draw to the next
/// (larpcity/larp PR #2606) instead of making them anew: off unless
/// `LARP_SCRATCH_REUSE=1`, or `scratchreuse=1` live.
pub(crate) fn scratch_reuse() -> bool {
    scratch_reuse_cell().load(Ordering::Relaxed)
}

fn split_late_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    off_by_default(&ON, "LARP_SPLIT_LATE", "large late submissions split into closed groups sent one after the other")
}

/// Whether a large submission sent late is split into closed groups, each
/// sent as soon as it is prepared (`crate::host::sendprep`, larpcity/larp
/// PR #3326): off unless `LARP_SPLIT_LATE=1`, or `splitlate=1` live.
pub(crate) fn split_late() -> bool {
    split_late_cell().load(Ordering::Relaxed)
}

fn one_lock_bind_cell() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    off_by_default(&ON, "LARP_ONE_LOCK_BIND", "a bound pipeline and its root signature kept under one lock")
}

/// Whether `crate::draw`'s bind keeps a pipeline and its root signature
/// under one lock of the list, naming the pipeline for the reports only at
/// its first bind (`crate::host::HostList::keep_pipeline`, larpcity/larp
/// PR #2416), instead of three locks at every change of pipeline: off
/// unless `LARP_ONE_LOCK_BIND=1`, or `onelockbind=1` live.
pub(crate) fn one_lock_bind() -> bool {
    one_lock_bind_cell().load(Ordering::Relaxed)
}
