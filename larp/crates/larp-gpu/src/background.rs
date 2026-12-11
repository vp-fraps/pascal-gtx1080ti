//! The D3D12 runtime's background work (the driver compiling shaders again
//! on its "D3D Background Thread"s, for minutes after pipelines were made
//! or loaded), switched off for the run with
//! `ID3D12Device6::SetBackgroundProcessingMode`: from subbon/opex
//! (`crates/larp-gpu/src/background.rs`, commit `6944d367`), itself from
//! dsvk/bandaid and Darner's `DARNER_D3D12_BACKGROUND` (all GPL-3.0). opex
//! says 30 to 150 ms of processor a frame in a traced heavy scene.
//!
//! Here it is off by default (the work is left as larp 1.3.0 leaves it):
//! `LARP_D3D12_BACKGROUND_OFF=1` at start, or `bgcut=1` in the live file
//! (`crate::livetune`), switches the work off; `bgcut=0` allows it again.

use windows::Win32::Graphics::Direct3D12::{
    D3D12_BACKGROUND_PROCESSING_MODE_ALLOWED, D3D12_BACKGROUND_PROCESSING_MODE_DISABLE_BACKGROUND_WORK,
    D3D12_MEASUREMENTS_ACTION_KEEP_ALL, ID3D12Device, ID3D12Device6,
};
use windows::core::Interface;

/// Called once the host device is made.
pub(crate) fn at_device(device: &ID3D12Device) {
    if !larp_core::switch::on("LARP_D3D12_BACKGROUND_OFF") {
        tracing::info!(
            "the runtime's background shader work is left as it is (default; LARP_D3D12_BACKGROUND_OFF=1, or bgcut=1 \
             live, switches it off)"
        );
        return;
    }
    set(device, true);
}

/// `bgcut=` in the live file: switches the work off (`true`) or allows it
/// again, on the host device if it is made.
pub(crate) fn live(cut: bool) {
    match crate::host::host_if_initialized() {
        Some(host) => set(&host.device, cut),
        None => tracing::info!(cut, "the runtime's background shader work: no host device yet, not changed"),
    }
}

fn set(device: &ID3D12Device, cut: bool) {
    let Ok(device6) = device.cast::<ID3D12Device6>() else {
        tracing::warn!("the device has no ID3D12Device6: the runtime's background shader work is left as it is");
        return;
    };
    let mode =
        if cut { D3D12_BACKGROUND_PROCESSING_MODE_DISABLE_BACKGROUND_WORK } else { D3D12_BACKGROUND_PROCESSING_MODE_ALLOWED };
    // SAFETY: a plain device setting; no event or out value.
    let set = unsafe { device6.SetBackgroundProcessingMode(mode, D3D12_MEASUREMENTS_ACTION_KEEP_ALL, None, None) };
    if cut {
        tracing::info!(ok = set.is_ok(), "the runtime's background shader work is switched off (LARP_D3D12_BACKGROUND_OFF, bgcut)");
    } else {
        tracing::info!(ok = set.is_ok(), "the runtime's background shader work is allowed again (bgcut=0)");
    }
}
