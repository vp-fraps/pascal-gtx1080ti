//! `LARP_SHADOW_FAR_FREEZE` (GTX10 pack; off by default; only with
//! `LARP_SHADOW_FAR_EVERY`): in the frames where the far cascades of the
//! sun's shadow atlas rest (not drawn, `crate::draw`), the passes that read
//! the atlas are given the far cascades' scales and offsets of the frame
//! they were last drawn in, moved by the camera's own motion since, so that
//! what they look up matches what the atlas holds. Without it the readers
//! take the cascades the title fitted anew for the frame, around another
//! centre (the shadows slide, or vanish when the depth range moved).
//!
//! What the title keeps where, read from a capture (11/12/2026, frames
//! 6445 to 7537, `LARP_DUMP_DRAW_BYTES`), for this title only:
//! - The readers (some 300 programs a frame: lighting, transparents…) read
//!   the cascades in one 656-byte constant view of a table, which the title
//!   writes on the CPU for each frame (filled from title memory, `draw.rs`
//!   `table_constants`): words 0..12 three rows whose columns `M` are the
//!   light's axes; for cascade `i`, scale `s_i` at word `36 + 4i` (x, y,
//!   depth, range) and offset `o_i` at word `52 + 4i` (x, y, depth, `i`).
//!   Positions are taken from the camera: `o_i = s_i * M (C_i - cam) + c`
//!   with `c` = (0, 0, 0.5), `C_i` the cascade's centre in the world.
//! - The draws to cell `i` of the atlas read a 480-byte view: the same axes
//!   (signs aside) at words 0..12, the scale `2 s_i` at words 16, 21, 26,
//!   (-0, -0, 0.5, 1) at words 28..32, the centre `C_i` at words 48..51.
//!
//! So in a resting frame `t`, with cascade 0 (drawn every frame) giving the
//! camera, the far cascade `i` drawn in frame `d` is looked up with
//! `s_i(d)` and `o' = s_i(d) * M (C_i(d) - C_0(t)) + s_i(d) / s_0(t) * (o_0(t) - c) + c`,
//! which the capture checks to 1e-8 on drawn frames (the title's own
//! offsets). The bytes are patched in the list's copy of the view at the
//! list's submission (after its fill), when the cascade draws the frame
//! needs have been recorded (the shadow lists go before the readers).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use crate::host::HostList;

/// The readers' view, in bytes and 32-bit words.
const READER: usize = 656;
const READER_WORDS: usize = READER / 4;
/// The view of the draws to the atlas.
const WRITER: usize = 480;

/// The cascades of the atlas.
const CASCADES: usize = 4;

/// Blocks patched, blocks left (a resting frame without the near cascade's
/// draw or a drawing to freeze), frames seen drawn, since the last line.
static PATCHED: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
static DRAWN: AtomicU64 = AtomicU64::new(0);

/// Whether it is on: the first cascade it freezes (the near ones are drawn
/// every frame), `None` when off. Read once.
fn first_far() -> Option<usize> {
    static ON: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let raw = std::env::var("LARP_SHADOW_FAR_FREEZE").ok()?;
        let v = raw.trim().to_ascii_lowercase();
        if matches!(v.as_str(), "" | "0" | "off" | "false" | "none") {
            return None;
        }
        if !matches!(v.as_str(), "1" | "on" | "true") {
            tracing::warn!(value = raw, "LARP_SHADOW_FAR_FREEZE: not a value (1 or off), ignored");
            return None;
        }
        let Some(keep) = crate::draw::far_keep() else {
            tracing::warn!("LARP_SHADOW_FAR_FREEZE: needs LARP_SHADOW_FAR_EVERY, ignored");
            return None;
        };
        let keep = keep as usize;
        if !(1..CASCADES).contains(&keep) {
            return None;
        }
        tracing::info!(
            near = keep,
            "shadows: the far cascades' constants frozen with the atlas in the frames it rests \
             (LARP_SHADOW_FAR_FREEZE)"
        );
        Some(keep)
    })
}

fn f(w: u32) -> f64 {
    f64::from(f32::from_bits(w))
}

/// The light's axes' words, signs aside (words 0..3, 4..7, 8..11 of both
/// views).
fn axes(w: &[u32]) -> [u32; 9] {
    [0, 1, 2, 4, 5, 6, 8, 9, 10].map(|i| w[i] & 0x7fff_ffff)
}

/// A draw's view of a cascade of the atlas: its axes, its scale across,
/// its centre.
#[derive(Clone, Copy, PartialEq)]
struct Cell {
    axes: [u32; 9],
    across: f64,
    centre: [f64; 3],
}

/// The cells seen in recent draws, the latest last (a few a frame).
static CELLS: Mutex<Vec<Cell>> = Mutex::new(Vec::new());
const CELLS_KEPT: usize = 64;

/// The cell of a draw that reads `w` (a 480-byte view), if it is one.
fn cell(w: &[u32]) -> Option<Cell> {
    let ends = w[28] & 0x7fff_ffff == 0
        && w[29] & 0x7fff_ffff == 0
        && w[30] == 0.5f32.to_bits()
        && w[31] == 1.0f32.to_bits()
        && w[15] == 1.0f32.to_bits()
        && w[51] == 1.0f32.to_bits();
    let across = f(w[16]);
    (ends && across > 0.0 && across.is_finite()).then(|| Cell { axes: axes(w), across, centre: [f(w[48]), f(w[49]), f(w[50])] })
}

/// The centre of the cascade of scale `s` (the readers' scale, half the
/// draws') in the frame of `axes` (the sun moves: they change from frame to
/// frame), from the latest draw to it.
fn centre(cells: &[Cell], axes: &[u32; 9], s: f64) -> Option<[f64; 3]> {
    cells
        .iter()
        .rev()
        .find(|c| c.axes == *axes && (c.across - 2.0 * s).abs() <= 4e-6 * c.across)
        .map(|c| c.centre)
}

/// The readers' view, as the title wrote it for a frame.
struct Block {
    words: [u32; READER_WORDS],
    /// What the submission puts in its place, once worked out, with the
    /// generation of the drawing it comes from.
    patch: Mutex<Option<(u64, Vec<u32>)>>,
}

/// Whether `w` (656 bytes) is the readers' view: the cascades' numbers in
/// their offsets' last word, the atlas's size (cells of a square, four of
/// them in a column), the scales positive.
fn is_reader(w: &[u32]) -> bool {
    let numbered = (0..CASCADES).all(|i| w[52 + 4 * i + 3] == (i as f32).to_bits());
    let cell = f(w[84]);
    let atlas = cell > 0.0 && w[85] == w[84] && w[92] == w[84] && f(w[93]) == 4.0 * cell;
    let scaled = (0..CASCADES).all(|i| f(w[36 + 4 * i]) > 0.0);
    numbered && atlas && scaled
}

/// The far cascades of the last frame they were drawn in, from its
/// readers' view: their scales, their centres (`None` for a
/// cascade no draw reached).
struct Drawn {
    axes: [u32; 9],
    scales: [[u32; 4]; CASCADES],
    centres: [Option<[f64; 3]>; CASCADES],
    /// The words of the frame's view the drawing was taken from.
    key: Vec<u32>,
    /// Resting frames seen since (distinct views).
    rested: u32,
    last: Vec<u32>,
}

/// The last drawing of the far cascades, and how many were seen (the
/// generation of the blocks' patches).
static DRAWING: Mutex<(Option<Drawn>, u64)> = Mutex::new((None, 0));

/// The same block for the binds of a frame: the latest few, by words.
static BLOCKS: Mutex<Vec<Arc<Block>>> = Mutex::new(Vec::new());
const BLOCKS_KEPT: usize = 4;

/// A table's constant view of `size` bytes at title `address`, filled into
/// the list's memory at `to` when it is submitted: a draw's view of a
/// cascade is noted, the readers' view patched at the submission in a
/// frame the far cascades rest.
pub(crate) fn bound(list: &HostList, to: *mut u8, address: u64, size: u32) {
    let size = size as usize;
    if size != READER && size != WRITER {
        return;
    }
    let Some(far) = first_far() else {
        return;
    };
    if crate::pieces::holds(address, size as u64) {
        return;
    }
    let mut bytes = [0u8; READER];
    {
        // Its source in place, as the fill reads it (`crate::safecopy`);
        // the title writes such a range before it binds it
        // (`crate::fillclose`).
        let _read = crate::safecopy::step();
        crate::host::copy_mapped(bytes.as_mut_ptr(), address as *const u8, size, false);
    }
    let mut words = [0u32; READER_WORDS];
    for (w, b) in words.iter_mut().zip(bytes.chunks_exact(4)) {
        *w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    }
    if size == WRITER {
        if let Some(c) = cell(&words[..WRITER / 4]) {
            let mut cells = CELLS.lock().unwrap_or_else(|e| e.into_inner());
            if !cells.iter().rev().take(8).any(|k| *k == c) {
                if cells.len() >= CELLS_KEPT {
                    cells.remove(0);
                }
                cells.push(c);
            }
        }
        return;
    }
    if !is_reader(&words) {
        return;
    }
    let block = {
        let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        match blocks.iter().find(|b| b.words == words) {
            Some(b) => b.clone(),
            None => {
                if blocks.len() >= BLOCKS_KEPT {
                    blocks.remove(0);
                }
                let b = Arc::new(Block { words, patch: Mutex::new(None) });
                blocks.push(b.clone());
                b
            }
        }
    };
    let to = to as usize;
    list.defer_host(move || submitted(&block, to, far));
}

/// At the list's submission, after the view's fill at `to`: a frame whose
/// far cascades were drawn is noted; in one where they rest, their scales
/// and offsets are replaced.
fn submitted(block: &Block, to: usize, far: usize) {
    let w = &block.words;
    let axes = axes(w);
    let scale = |i: usize| f(w[36 + 4 * i]);
    let (near, far_drawn) = {
        let cells = CELLS.lock().unwrap_or_else(|e| e.into_inner());
        let centres: [Option<[f64; 3]>; CASCADES] = std::array::from_fn(|i| centre(&cells, &axes, scale(i)));
        let far_drawn = std::array::from_fn(|i| centres[i].filter(|_| i >= far));
        (Near { first: centres[0], second: centres[1].filter(|_| far >= 2) }, far_drawn)
    };
    let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
    if far_drawn.iter().any(Option::is_some) {
        // Drawn in this frame: what the next resting frames look up.
        if drawing.0.as_ref().is_none_or(|d| d.key != w[..]) {
            drawing.0 = Some(Drawn {
                axes,
                scales: std::array::from_fn(|i| std::array::from_fn(|k| w[36 + 4 * i + k])),
                centres: far_drawn,
                key: w.to_vec(),
                rested: 0,
                last: Vec::new(),
            });
            drawing.1 += 1;
            DRAWN.fetch_add(1, Relaxed);
        }
        return;
    }
    let generation = drawing.1;
    let Some(drawn) = drawing.0.as_mut() else {
        LEFT.fetch_add(1, Relaxed);
        return;
    };
    if drawn.last != w[..] {
        drawn.last = w.to_vec();
        drawn.rested += 1;
    }
    let mut patch = block.patch.lock().unwrap_or_else(|e| e.into_inner());
    if patch.as_ref().is_none_or(|(g, _)| *g != generation) {
        // Worked out once per frame's view; not while cascade 0's draw of
        // the frame is not seen yet (a pass before the shadows').
        *patch = (drawn.rested <= 16).then(|| frozen(w, drawn, near, far)).flatten().map(|p| (generation, p));
    }
    drop(drawing);
    match patch.as_ref() {
        Some((_, words)) => {
            let n = (CASCADES - far) * 4;
            // SAFETY: `to` is the view's 656 bytes in the list's scratch
            // memory, which it holds until its reset; the fill wrote them
            // before this step.
            unsafe {
                let to = to as *mut u32;
                std::ptr::copy_nonoverlapping(words.as_ptr(), to.add(36 + 4 * far), n);
                std::ptr::copy_nonoverlapping(words[n..].as_ptr(), to.add(52 + 4 * far), n);
            }
            PATCHED.fetch_add(1, Relaxed);
        }
        None => {
            LEFT.fetch_add(1, Relaxed);
        }
    }
}

/// The centres of the near cascades in a frame, from their draws: the
/// first (it gives the camera), the second (a check), if seen.
#[derive(Clone, Copy)]
struct Near {
    first: Option<[f64; 3]>,
    second: Option<[f64; 3]>,
}

/// The offsets' constant part, (0, 0, 0.5).
const C: [f64; 3] = [0.0, 0.0, 0.5];

/// The far cascades' scales then offsets (words) for a resting frame's view
/// `w`, from `drawn`, with the centres of the near cascades in this frame;
/// `None` when they cannot be worked out or would leave the cells.
fn frozen(w: &[u32], drawn: &Drawn, near: Near, far: usize) -> Option<Vec<u32>> {
    let first = near.first?;
    // The light's axes may turn slowly (the sun moves): not too far.
    let turned = drawn.axes.iter().zip(axes(w)).any(|(a, b)| (f(*a) - f(b)).abs() > 1e-3);
    if turned {
        return None;
    }
    // The axes as columns of the three rows: M[a] = (w[a], w[4 + a], w[8 + a]).
    let m = |a: usize| [f(w[a]), f(w[4 + a]), f(w[8 + a])];
    let dot = |a: usize, d: [f64; 3]| {
        let ma = m(a);
        ma[0] * d[0] + ma[1] * d[1] + ma[2] * d[2]
    };
    // Cascade `i`'s offsets less the constant part, over its scales: where
    // its centre is from the camera along the axes.
    let from_camera = |i: usize, a: usize| (f(w[52 + 4 * i + a]) - C[a]) / f(w[36 + 4 * i + a]);
    // The second near cascade's draw must agree with the first's (the same
    // camera): else a draw of another frame was taken for this one's.
    if let Some(second) = near.second {
        let d = [first[0] - second[0], first[1] - second[1], first[2] - second[2]];
        if (0..3).any(|a| (dot(a, d) - (from_camera(0, a) - from_camera(1, a))).abs() > 0.005) {
            return None;
        }
    }
    let mut scales = Vec::with_capacity((CASCADES - far) * 4);
    let mut offsets = Vec::with_capacity((CASCADES - far) * 4);
    for i in far..CASCADES {
        let fresh_s = &w[36 + 4 * i..40 + 4 * i];
        let fresh_o = &w[52 + 4 * i..56 + 4 * i];
        let Some(centre) = drawn.centres[i] else {
            // No draw reached it when it was drawn: left as the title wrote it.
            scales.extend_from_slice(fresh_s);
            offsets.extend_from_slice(fresh_o);
            continue;
        };
        let s: [f64; 3] = std::array::from_fn(|a| f(drawn.scales[i][a]));
        // o' = s (M (C_i(d) - C_0(t)) + (o_0(t) - c) / s_0(t)) + c.
        let d = [centre[0] - first[0], centre[1] - first[1], centre[2] - first[2]];
        let o: [f64; 3] = std::array::from_fn(|a| s[a] * (dot(a, d) + from_camera(0, a)) + C[a]);
        // Half a cell or more from where the title put it: a cut, not a
        // motion; left as the title wrote it.
        if (0..3).any(|a| !o[a].is_finite() || (o[a] - f(fresh_o[a])).abs() > 0.5) {
            scales.extend_from_slice(fresh_s);
            offsets.extend_from_slice(fresh_o);
            continue;
        }
        scales.extend_from_slice(&drawn.scales[i]);
        offsets.extend(o.iter().map(|x| (*x as f32).to_bits()));
        offsets.push(fresh_o[3]);
    }
    scales.extend(offsets);
    Some(scales)
}

/// The frame line's part, if it is on.
pub(crate) fn line(frames: f64) {
    let (patched, left, drawn) = (PATCHED.swap(0, Relaxed), LEFT.swap(0, Relaxed), DRAWN.swap(0, Relaxed));
    if first_far().is_some() && frames > 0.0 && (patched != 0 || left != 0 || drawn != 0) {
        tracing::info!(
            "shadows: far cascades frozen with the atlas: {:.0} reader views a frame patched, {:.0} left as \
             written, {:.2} drawings a frame taken",
            patched as f64 / frames,
            left as f64 / frames,
            drawn as f64 / frames
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // From the capture of 11/12/2026 (`LARP_DUMP_DRAW_BYTES`): the readers'
    // view of a frame whose far cascades were drawn (`DRAWN_VIEW`) and of the
    // next one, which rests (`RESTING_VIEW`); the draw views of cascade 0 and
    // 2 in the first, of cascade 0 in the second.
    const DRAWN_VIEW: &[&str] = &[
        "3eb3f82c be13b3a9 3f6ccd59 bd5ed5a3 bf6fa9f1 bd5dd366 3eb1d20d 40fffffd 00000000 bf7cf17b be1dc501 3d400000",
        "00000000 00000000 00000000 40800000 c197fffe 3d6f845d 3a800000 3e4ccccd 3b978e9d 3da9b457 3e800000 00000000",
        "410aa8f7 4079624f 3f9c2f01 3eccf447 45e6b6f0 45cf7932 4528eaae 44aa82a4 beac1686 40fffffe 3f800000 40400000",
        "3da68d91 3da68f42 3c0a9adb 42ec69ba 3d15c672 3d15c672 3b8a9adb 436c69ba 3c3b9a06 3c3b9a06 3b553d02 4399ab1f",
        "3b762ed8 3b762ef5 3b0a9adb 43ec69ba bf383125 bdf7aa92 3efbc7e7 00000000 bef379e4 bd767c64 3efd1d1e 3f800000",
        "beac249b bd38a6f3 3efaf8b5 40000000 bed377af bd601a73 3ef3d5ad 40400000 3900efdc 390f6167 39e4f0d8 3b8dc02e",
        "3e270a3e 3e401893 3e50cccd 3f29a667 3b449ba6 3b1374bc 3b449ba6 3b75c290 3f800000 3f800000 3f800000 3d4ccccd",
        "44400000 44400000 3aaaaaab 3aaaaaab 43c00000 43c00000 3b2aaaab 3b2aaaab 44400000 45400000 3aaaaaab 39aaaaab",
        "bf6ccd59 beb1d20d 3e1dc501 3f800000 c5050cfb c5a1d311 414bcbbb 3d23d70a 00000000 3f800000 3e800000 3eacacad",
        "3c832956 3d11daab 3de8e400 3eb178eb 3e1d89d9 3f800000 00000000 00000000 bec8b06b bc196728 3e7a588b 3e772436",
        "00000000 becdea1b bdc64902 bdc3bf45 bdc89f32 3d197453 bf7a6e08 bf77396d 00000000 00000000 bea5f6de 00000000",
        "38136e53 b8c45526 00000000 3f001dac b745aa84 b6946eaa b8d00c3f 3ef73736 3f6dc221 3eb289dd be00de8c 46361688",
        "00000000 00000000 00000000 00000000 bf80761c 3de66eb0 3ed8a1c4 3ed8a17d bef2dec5 be72d2b2 bf656b29 bf656ade",
        "3969ad42 3ffa5b3d be08e745 be08e718 3b657f32 bc34b4b4 40fe66b8 40fffffe",
    ];
    const RESTING_VIEW: &[&str] = &[
        "3eb3f49d be13b3d7 3f6cce05 bd5ed51e bf6faa9d bd5dcea9 3eb1ce8a 40fffffd 00000000 bf7cf17c be1dc4c3 3d400000",
        "00000000 00000000 00000000 40800000 c197fffe 3d6ffe16 3a800000 3e4ccccd 3b978e9d 3da9b457 3e800000 00000000",
        "410aaa60 40795138 3f9c27a1 3eccea14 45e6aa01 45cf5d3e 4528d786 44aa6ede beac15ad 40fffffe 3f800000 40400000",
        "3da68f42 3da68f42 3c0aa409 42ec5a13 3d15bc2e 3d15bb7f 3b8aa409 436c5a13 3c3b912a 3c3b90e5 3b554b22 4399a0f2",
        "3b762297 3b762279 3b0aa409 43ec5a13 bf3849e8 bdf450aa 3efbc8d5 00000000 bef3ee89 bd7f2493 3efd1cd1 3f800000",
        "bead14ae bd34aa60 3efaf773 40000000 bed20972 bd5ec1de 3ef3d2f5 40400000 3900ee8d 390f6be3 39e4fbfc 3b8dc74d",
        "3e270a3e 3e401893 3e50cccd 3f29a667 3b449ba6 3b1374bc 3b449ba6 3b75c290 3f800000 3f800000 3f800000 3d4ccccd",
        "44400000 44400000 3aaaaaab 3aaaaaab 43c00000 43c00000 3b2aaaab 3b2aaaab 44400000 45400000 3aaaaaab 39aaaaab",
        "bf6cce05 beb1ce8a 3e1dc4c3 3f800000 c5050cfb c5a1d311 414bcbbb 3d23d70a 00000000 3f800000 3e800000 3d888889",
        "3c832800 3d11e4ab 3de8ef00 3eb181c0 3e1d89d9 3f800000 00000000 00000000 bec8b06b bc196728 3e7a588b 3e772436",
        "00000000 becdea1b bdc64902 bdc3bf45 bdc89f32 3d197453 bf7a6e08 bf77396d 00000000 00000000 bea5f6de 00000000",
        "38136b68 b8c455b3 00000000 3f002c39 b7459775 b6945d02 b8d00c94 3ef735c4 3f6dc32d 3eb2869e be00d1c5 46362887",
        "00000000 00000000 00000000 00000000 bf80602e 3de83cee 3ed89ba2 3ed89b5b bef2edfb be74f23b bf6569c4 bf656979",
        "38fb9c23 3ffa30a0 be09337c be09334f 3be57e7b 3b6ab71e 40fe66b9 40ffffff",
    ];
    const DRAWN_CELL0: &[&str] = &[
        "3eb3f82c 3e13b3a9 bf6ccd59 00000000 bf6fa9f1 3d5dd366 beb1d20d 00000000 00000000 3f7cf17b 3e1dc501 00000000",
        "00000000 00000000 00000000 3f800000 3e268d91 00000000 00000000 00000000 00000000 3e268f42 00000000 00000000",
        "00000000 00000000 bc0a9adb 00000000 80000000 80000000 3f000000 3f800000 3eb3f82c bf6fa9f1 00000000 00000000",
        "3e13b3a9 3d5dd366 3f7cf17b 00000000 bf6ccd59 beb1d20d 3e1dc501 00000000 00000000 00000000 00000000 3f800000",
        "450ce61d 459812a9 c1d11a50 3f800000",
    ];
    const DRAWN_CELL2: &[&str] = &[
        "3eb3f82c 3e13b3a9 bf6ccd59 00000000 bf6fa9f1 3d5dd366 beb1d20d 00000000 00000000 3f7cf17b 3e1dc501 00000000",
        "00000000 00000000 00000000 3f800000 3cbb9a06 00000000 00000000 00000000 00000000 3cbb9a06 00000000 00000000",
        "00000000 00000000 bb553d02 00000000 80000000 80000000 3f000000 3f800000 3eb3f82c bf6fa9f1 00000000 00000000",
        "3e13b3a9 3d5dd366 3f7cf17b 00000000 bf6ccd59 beb1d20d 3e1dc501 00000000 00000000 00000000 00000000 3f800000",
        "450c5a21 4598a7b2 c1bb373c 3f800000",
    ];
    const RESTING_CELL0: &[&str] = &[
        "3eb3f49d 3e13b3d7 bf6cce05 00000000 bf6faa9d 3d5dcea9 beb1ce8a 00000000 00000000 3f7cf17c 3e1dc4c3 00000000",
        "00000000 00000000 00000000 3f800000 3e268f42 00000000 00000000 00000000 00000000 3e268f42 00000000 00000000",
        "00000000 00000000 bc0aa409 00000000 80000000 80000000 3f000000 3f800000 3eb3f49d bf6faa9d 00000000 00000000",
        "3e13b3d7 3d5dcea9 3f7cf17c 00000000 bf6cce05 beb1ce8a 3e1dc4c3 00000000 00000000 00000000 00000000 3f800000",
        "450cd795 459821fe c1d05d2d 3f800000",
    ];

    fn words(lines: &[&str], len: usize) -> Vec<u32> {
        let mut w: Vec<u32> =
            lines.iter().flat_map(|l| l.split_whitespace()).map(|h| u32::from_str_radix(h, 16).unwrap()).collect();
        w.resize(len, 0);
        w
    }

    fn drawn(view: &[u32], cell2: &Cell) -> Drawn {
        Drawn {
            axes: axes(view),
            scales: std::array::from_fn(|i| std::array::from_fn(|k| view[36 + 4 * i + k])),
            centres: [None, None, Some(cell2.centre), None],
            key: view.to_vec(),
            rested: 0,
            last: Vec::new(),
        }
    }

    #[test]
    fn views_recognised() {
        let view = words(DRAWN_VIEW, READER_WORDS);
        assert!(is_reader(&view));
        assert!(!is_reader(&[0u32; READER_WORDS]));
        let c2 = cell(&words(DRAWN_CELL2, WRITER / 4)).expect("a cell's view");
        assert!((c2.across - 2.0 * f(view[36 + 8])).abs() <= 4e-6 * c2.across);
        assert!(cell(&view[..WRITER / 4]).is_none());
    }

    /// In the frame drawn, the offsets worked out from the centres are the
    /// title's own.
    #[test]
    fn drawn_frame_gives_the_titles_offsets() {
        let view = words(DRAWN_VIEW, READER_WORDS);
        let c0 = cell(&words(DRAWN_CELL0, WRITER / 4)).unwrap();
        let c2 = cell(&words(DRAWN_CELL2, WRITER / 4)).unwrap();
        let p = frozen(&view, &drawn(&view, &c2), Near { first: Some(c0.centre), second: None }, 2).unwrap();
        // Cascade 2: scales at 0..4, offsets at 8..12.
        assert_eq!(p[..4], view[44..48]);
        for a in 0..3 {
            assert!((f(p[8 + a]) - f(view[60 + a])).abs() < 1e-6, "axis {a}");
        }
        // Cascade 3 had no draw: left as written.
        assert_eq!(p[4..8], view[48..52]);
        assert_eq!(p[12..16], view[64..68]);
    }

    /// In the next frame, which rests, cascade 2 is looked up where it was
    /// drawn, moved by the camera's motion (worked out apart from the
    /// capture: -0.312066, -0.044116, 0.490795; the title's offsets for
    /// that frame are -0.338048, -0.044108, 0.490169).
    #[test]
    fn resting_frame_follows_the_drawing() {
        let first = words(DRAWN_VIEW, READER_WORDS);
        let view = words(RESTING_VIEW, READER_WORDS);
        let c0 = cell(&words(RESTING_CELL0, WRITER / 4)).unwrap();
        let c2 = cell(&words(DRAWN_CELL2, WRITER / 4)).unwrap();
        let p = frozen(&view, &drawn(&first, &c2), Near { first: Some(c0.centre), second: None }, 2).unwrap();
        assert_eq!(p[..4], first[44..48]);
        let want = [-0.312066, -0.044116, 0.490795];
        for a in 0..3 {
            assert!((f(p[8 + a]) - want[a]).abs() < 2e-6, "axis {a}: {}", f(p[8 + a]));
        }
        assert_eq!(p[11], view[63]);
    }
}
