//! Crowd and traffic density while the title runs (`larp_game::hooks::Population`),
//! taken from VODKA 0.5.0 (skuza-oss/vodka `crates/larp-hle/src/population.rs`,
//! GPL-3.0-or-later; larpcity/larp#2563 by its note). The title's density
//! getters return a multiplier in `xmm0`; the detours (`apps/larp` `hooks.rs`
//! `population`) multiply it by ours. Fewer people and cars in the street:
//! less for the title's threads to simulate and fewer draws to translate.
//! At 100 % (the default) nothing changes.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const MOST: f32 = 1.5;

/// The detours' own multipliers, read by their `vmulss`.
struct Targets {
    crowd_cap: &'static AtomicU32,
    crowd: &'static AtomicU32,
    traffic: &'static AtomicU32,
}

struct State {
    crowd: AtomicU32,
    traffic: AtomicU32,
    crowd_hooked: AtomicBool,
    traffic_hooked: AtomicBool,
    targets: OnceLock<Targets>,
}

static STATE: State = State::new();

fn clamp(scale: Option<f32>) -> f32 {
    match scale {
        Some(v) if v.is_finite() => v.clamp(0.0, MOST),
        _ => 1.0,
    }
}

fn get(cell: &AtomicU32) -> f32 {
    f32::from_bits(cell.load(Ordering::Acquire))
}

impl State {
    const fn new() -> Self {
        Self {
            crowd: AtomicU32::new(1.0_f32.to_bits()),
            traffic: AtomicU32::new(1.0_f32.to_bits()),
            crowd_hooked: AtomicBool::new(false),
            traffic_hooked: AtomicBool::new(false),
            targets: OnceLock::new(),
        }
    }

    /// What the detours read: ours where all of a group's detours are in,
    /// else 1. The active people's cap never goes above the pool's (≤ 1).
    fn sync(&self) {
        let Some(t) = self.targets.get() else {
            return;
        };
        let crowd = if self.crowd_hooked.load(Ordering::Acquire) { get(&self.crowd) } else { 1.0 };
        let traffic = if self.traffic_hooked.load(Ordering::Acquire) { get(&self.traffic) } else { 1.0 };
        t.crowd_cap.store(crowd.min(1.0).to_bits(), Ordering::Release);
        t.crowd.store(crowd.to_bits(), Ordering::Release);
        t.traffic.store(traffic.to_bits(), Ordering::Release);
    }
}

/// The detours' multipliers, in the binary crate (a `vmulss` reads them
/// RIP-relative).
pub fn set_hook_targets(crowd_cap: &'static AtomicU32, crowd: &'static AtomicU32, traffic: &'static AtomicU32) {
    let _ = STATE.targets.set(Targets { crowd_cap, crowd, traffic });
    STATE.sync();
}

/// Whether all detours of each group are in; a group with one missing
/// stays at 1.
pub fn mark_hooked(crowd: bool, traffic: bool) {
    STATE.crowd_hooked.store(crowd, Ordering::Release);
    STATE.traffic_hooked.store(traffic, Ordering::Release);
    STATE.sync();
}

/// People in the street, 0 to 1.5 (`None`: 1).
pub fn set_crowd(scale: Option<f32>) {
    STATE.crowd.store(clamp(scale).to_bits(), Ordering::Release);
    STATE.sync();
    tracing::info!(crowd = get(&STATE.crowd), "population: crowd density");
}

/// Cars on the roads and parked, 0 to 1.5 (`None`: 1).
pub fn set_traffic(scale: Option<f32>) {
    STATE.traffic.store(clamp(scale).to_bits(), Ordering::Release);
    STATE.sync();
    tracing::info!(traffic = get(&STATE.traffic), "population: traffic density");
}

/// The menu's line when the detours are not in for this build.
pub fn crowd_status() -> String {
    if STATE.crowd_hooked.load(Ordering::Acquire) {
        String::new()
    } else {
        "No crowd density hook for this game build.".to_owned()
    }
}

/// The menu's line when the detours are not in for this build.
pub fn traffic_status() -> String {
    if STATE.traffic_hooked.load(Ordering::Acquire) {
        String::new()
    } else {
        "No traffic density hook for this game build.".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_clamped_and_a_partial_group_stays_at_one() {
        assert_eq!(clamp(None), 1.0);
        assert_eq!(clamp(Some(-0.5)), 0.0);
        assert_eq!(clamp(Some(2.5)), 1.5);
        assert_eq!(clamp(Some(f32::NAN)), 1.0);
        assert_eq!(clamp(Some(f32::INFINITY)), 1.0);

        static CAP: AtomicU32 = AtomicU32::new(0);
        static CROWD: AtomicU32 = AtomicU32::new(0);
        static TRAFFIC: AtomicU32 = AtomicU32::new(0);
        let state = State::new();
        state.crowd.store(1.25_f32.to_bits(), Ordering::Release);
        state.traffic.store(0.5_f32.to_bits(), Ordering::Release);
        let _ = state.targets.set(Targets { crowd_cap: &CAP, crowd: &CROWD, traffic: &TRAFFIC });
        state.sync();
        assert_eq!((get(&CAP), get(&CROWD), get(&TRAFFIC)), (1.0, 1.0, 1.0));
        state.traffic_hooked.store(true, Ordering::Release);
        state.sync();
        assert_eq!((get(&CAP), get(&CROWD), get(&TRAFFIC)), (1.0, 1.0, 0.5));
        state.crowd_hooked.store(true, Ordering::Release);
        state.sync();
        assert_eq!((get(&CAP), get(&CROWD), get(&TRAFFIC)), (1.0, 1.25, 0.5));
    }
}
