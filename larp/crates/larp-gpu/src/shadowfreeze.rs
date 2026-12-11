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
//!   writes on the CPU for each frame, in its graphics heap: words 0..12
//!   three rows whose columns `M` are the light's axes; for cascade `i`,
//!   scale `s_i` at word `36 + 4i` (x, y, depth, range) and offset `o_i` at
//!   word `52 + 4i` (x, y, depth, `i`). Positions are taken from the
//!   camera: `o_i = s_i * M (C_i - cam) + c` with `c` = (0, 0, 0.5), `C_i`
//!   the cascade's centre in the world.
//! - The draws to cell `i` of the atlas read a 480-byte view: the same axes
//!   (signs aside) at words 0..12, the scale `2 s_i` at words 16, 21, 26,
//!   (-0, -0, 0.5, 1) at words 28..32, the centre `C_i` at words 48..51.
//!
//! So in a resting frame `t`, with cascade 0 (drawn every frame) giving the
//! camera, the far cascade `i` drawn in frame `d` is looked up with
//! `s_i(d)` and `o' = s_i(d) * M (C_i(d) - C_0(t)) + s_i(d) / s_0(t) * (o_0(t) - c) + c`,
//! which the capture checks to 1e-8 on drawn frames (the title's own
//! offsets).
//!
//! Where: both views lie in the title's graphics heap, which the card reads
//! where it is (`crate::heapfeed`, the fed heap: a table's constant view
//! there is read in the heap view, no copy of the list's). So the views are
//! seen where a bind walks a table's entries (`draw.rs` `list_entry`), and
//! the readers' bytes are changed in title memory itself (the title writes
//! the view once for its frame and never reads it back), as the layer's own
//! write that goes up to the card buffer (`crate::watch::our_write`). That
//! is done at the submission of the first list that binds the view, when
//! the cascades' draws its frame needs have been recorded (the shadow lists
//! go before the readers'): its copy goes up ahead of that submission.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use crate::host::HostList;

/// The readers' view, in bytes and 32-bit words.
const READER: usize = 656;
const READER_WORDS: usize = READER / 4;
/// The view of the draws to the atlas.
const WRITER: usize = 480;

/// The cascades of the atlas.
const CASCADES: usize = 4;

/// Counts since the last line, for the line that says what was seen and
/// why nothing was changed ([`line`]).
mod at {
    /// Constant views of 480 and 656 bytes seen at binds, and of them the
    /// cascades' draws' views and the readers' views recognised.
    pub(super) const SEEN_480: usize = 0;
    pub(super) const CELLS: usize = 1;
    pub(super) const SEEN_656: usize = 2;
    pub(super) const READERS: usize = 3;
    /// Readers' views at the submissions of lists that bind them: of a
    /// frame whose far cascades were drawn, changed, left for want of a
    /// drawing, of cascade 0's draw of the frame (both looked for again at
    /// the next submission; counted once a view), cascade 1 not agreeing, the sun turned, too
    /// many frames since the drawing, every far cascade left (no draw
    /// reached it, or a cut), the title's bytes changed meanwhile.
    pub(super) const DRAWN: usize = 4;
    pub(super) const PATCHED: usize = 5;
    pub(super) const NO_DRAWING: usize = 6;
    pub(super) const NO_NEAR: usize = 7;
    pub(super) const NEAR_DIFFERS: usize = 8;
    pub(super) const TURNED: usize = 9;
    pub(super) const OLD: usize = 10;
    pub(super) const ALL_LEFT: usize = 11;
    pub(super) const UNREAD: usize = 12;
    /// A readers' view met before any draw to the atlas; a drawn frame's
    /// view whose far cascades' draws are not seen yet (counted once a
    /// view).
    pub(super) const NO_ATLAS: usize = 13;
    pub(super) const DRAWN_WAITS: usize = 14;
    /// The changed views' frames since the drawing, summed (their mean in
    /// the line), and the most of them.
    pub(super) const AGES: usize = 15;
    /// Readers' views forgotten (older than the latest `BLOCKS_KEPT`) with
    /// no submission having dealt with them, left as the title wrote them:
    /// of a resting frame whose cascade 0 draw came after its last
    /// submission (it ran before the frame's shadows); of a drawn frame
    /// whose far draws never came; of no cascade any draw had (their axes
    /// in no draw: another light or view than the sun's atlas).
    pub(super) const NEVER_LATE: usize = 16;
    pub(super) const NEVER_DRAWN: usize = 17;
    pub(super) const NEVER_ALIEN: usize = 18;
    /// A resting frame's view whose drawing (the last frame the far
    /// cascades were decided drawn in, as it was bound) is not the one
    /// noted: that frame's views were not dealt with, and the atlas holds
    /// a newer drawing than the noted one (frames 4 and 5 after the
    /// drawing were seen, 11/12).
    pub(super) const MISSED: usize = 19;
    pub(super) const N: usize = 20;
}
static COUNTS: [AtomicU64; at::N] = [const { AtomicU64::new(0) }; at::N];
/// The most frames since the drawing among the changed views (per line).
static MOST_AGE: AtomicU64 = AtomicU64::new(0);

fn count(i: usize) {
    COUNTS[i].fetch_add(1, Relaxed);
}

/// A counter's name, for the capture's lines ([`note`]).
fn name(i: usize) -> &'static str {
    match i {
        at::NO_DRAWING => "no drawing",
        at::NO_NEAR => "no cascade 0 draw",
        at::NEAR_DIFFERS => "cascade 1 differs",
        at::TURNED => "sun turned",
        at::DRAWN_WAITS => "drawn frame waiting for its far draws",
        _ => "?",
    }
}

/// In a build with diagnostics, what became of a readers' view, as a line
/// of the captured frame's operations (`frame-<n>-ops.txt`, F7).
fn note(block: &Block, what: impl FnOnce() -> String) {
    note_in(0, block, what);
}

/// [`note`], in the line of a list (its first bind).
fn note_in(list: usize, block: &Block, what: impl FnOnce() -> String) {
    #[cfg(feature = "diagnostics")]
    crate::capture::op(list, || {
        format!(
            "shadowfreeze: readers' view {:#x} of frame {} ({}, last drawn {:?}): {}",
            block.address,
            block.frame,
            if block.drawn { "drawn" } else { "resting" },
            block.last_drawn,
            what()
        )
    });
    #[cfg(not(feature = "diagnostics"))]
    let _ = (list, block, what);
}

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

/// Whether it is on (a bind's table walk asks before it looks at a
/// constant view).
pub(crate) fn on() -> bool {
    first_far().is_some()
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

/// The readers' view of a frame, at its address in title memory.
struct Block {
    address: u64,
    words: [u32; READER_WORDS],
    /// Whether the far cascades are drawn in its frame, as the atlas's
    /// draws decide it (`crate::draw::far_drawn_now`) at its first bind.
    drawn: bool,
    /// Its frame's number then, and the far cascades' rhythm (one frame in
    /// `every`).
    frame: u64,
    every: u64,
    /// The last frame the far cascades were decided drawn in, then: the
    /// drawing the atlas holds for it.
    last_drawn: Option<u64>,
    /// Whether a submission dealt with it for good.
    done: Mutex<bool>,
    /// Whether a submission looked for what was not there yet (counted
    /// once).
    waited: AtomicBool,
}

impl Block {
    /// Counts `why` the first time a submission has to wait for it.
    fn wait(&self, why: usize) {
        if !self.waited.swap(true, Relaxed) {
            count(why);
            note(self, || format!("waits: {}", name(why)));
        }
    }

    /// Why no submission dealt with it, as it is forgotten.
    fn never(&self, cells: &[Cell]) -> usize {
        let axes = axes(&self.words);
        if !cells.iter().any(|c| c.axes == axes) {
            at::NEVER_ALIEN
        } else if self.drawn {
            at::NEVER_DRAWN
        } else {
            at::NEVER_LATE
        }
    }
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
/// readers' view: their scales, their centres (`None` for a cascade no draw
/// reached).
struct Drawn {
    axes: [u32; 9],
    scales: [[u32; 4]; CASCADES],
    centres: [Option<[f64; 3]>; CASCADES],
    /// The frame's number. A resting frame's views, a few dozen a frame,
    /// follow it while their frame is at most `2 × every` after it (the 1st
    /// version counted the views, not the frames, and let most of them go
    /// after 16: seen in play, 11/12).
    frame: u64,
}

/// The last drawing of the far cascades.
static DRAWING: Mutex<Option<Drawn>> = Mutex::new(None);

/// The readers' views met lately, by address and words: the title's as
/// it wrote them, and those the layer wrote in their place (met again at
/// later binds, left alone).
static BLOCKS: Mutex<Vec<Arc<Block>>> = Mutex::new(Vec::new());
static WRITTEN: Mutex<Vec<(u64, [u32; READER_WORDS])>> = Mutex::new(Vec::new());
/// A few dozen readers' views a frame (seen in play, 11/12).
const BLOCKS_KEPT: usize = 128;

/// A bind of `list` names a table's constant view of `size` bytes at title
/// `address`: a draw's view of a cascade is noted; for the readers' view, a
/// step at the list's submission deals with it.
pub(crate) fn seen(list: &HostList, address: u64, size: u32) {
    let size = size as usize;
    if size != READER && size != WRITER {
        return;
    }
    let Some(far) = first_far() else {
        return;
    };
    count(if size == WRITER { at::SEEN_480 } else { at::SEEN_656 });
    if address == 0 || crate::pieces::holds(address, size as u64) {
        return;
    }
    let mut bytes = [0u8; READER];
    {
        // Its source in place, as a fill reads it (`crate::safecopy`); the
        // title writes such a range before it binds it (`crate::fillclose`).
        let _read = crate::safecopy::step();
        crate::host::copy_mapped(bytes.as_mut_ptr(), address as *const u8, size, false);
    }
    let mut words = [0u32; READER_WORDS];
    for (w, b) in words.iter_mut().zip(bytes.chunks_exact(4)) {
        *w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    }
    if size == WRITER {
        if let Some(c) = cell(&words[..WRITER / 4]) {
            count(at::CELLS);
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
    count(at::READERS);
    if WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(a, w)| *a == address && *w == words) {
        return;
    }
    let block = {
        let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        match blocks.iter().find(|b| b.address == address && b.words == words) {
            Some(b) => b.clone(),
            None => {
                let Some((drawn, frame, every, last_drawn)) = crate::draw::far_drawn_now() else {
                    count(at::NO_ATLAS);
                    return;
                };
                if blocks.len() >= BLOCKS_KEPT {
                    let gone = blocks.remove(0);
                    if !*gone.done.lock().unwrap_or_else(|e| e.into_inner()) {
                        count(gone.never(&CELLS.lock().unwrap_or_else(|e| e.into_inner())));
                    }
                }
                let b = Arc::new(Block {
                    address,
                    words,
                    drawn,
                    frame,
                    every,
                    last_drawn,
                    done: Mutex::new(false),
                    waited: AtomicBool::new(false),
                });
                blocks.push(b.clone());
                note_in(std::ptr::from_ref(list) as usize, &b, || "first bound".to_owned());
                b
            }
        }
    };
    if *block.done.lock().unwrap_or_else(|e| e.into_inner()) {
        return;
    }
    list.defer_host(move || submitted(&block, far));
}

/// At the submission of a list that binds the readers' view `block`: in a
/// frame whose far cascades are drawn, their drawing is noted; in one where
/// they rest, their scales and offsets are replaced in title memory. What
/// is not there yet (the cascades' draws of the frame, recorded in lists
/// still to come) is looked for again at the next list's submission.
fn submitted(block: &Block, far: usize) {
    let mut done = block.done.lock().unwrap_or_else(|e| e.into_inner());
    if *done {
        return;
    }
    let w = &block.words;
    let axes = axes(w);
    let scale = |i: usize| f(w[36 + 4 * i]);
    let centres: [Option<[f64; 3]>; CASCADES] = {
        let cells = CELLS.lock().unwrap_or_else(|e| e.into_inner());
        std::array::from_fn(|i| centre(&cells, &axes, scale(i)))
    };
    let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
    if block.drawn {
        // Drawn in this frame: what the next resting frames look up, once
        // a draw to a far cascade of the frame is seen.
        if centres[far..].iter().all(Option::is_none) {
            block.wait(at::DRAWN_WAITS);
            return;
        }
        *drawing = Some(Drawn {
            axes,
            scales: std::array::from_fn(|i| std::array::from_fn(|k| w[36 + 4 * i + k])),
            centres: std::array::from_fn(|i| centres[i].filter(|_| i >= far)),
            frame: block.frame,
        });
        count(at::DRAWN);
        note(block, || format!("drawing taken, far centres {:?}", &centres[far..]));
        *done = true;
        return;
    }
    let Some(drawn) = drawing.as_ref() else {
        block.wait(at::NO_DRAWING);
        return;
    };
    // Its frame's age since the drawing: 1 to `every - 1` as a rule, more
    // when a drawn frame's draws came late; a frame before it (its
    // submission after the drawing's) is not looked up.
    let age = block.frame.wrapping_sub(drawn.frame);
    if block.frame < drawn.frame || age > 2 * block.every || block.last_drawn.is_some_and(|d| d < drawn.frame) {
        count(at::OLD);
        note(block, || format!("left: too old (drawing of frame {})", drawn.frame));
        *done = true;
        return;
    }
    if block.last_drawn.is_some_and(|d| d > drawn.frame) {
        count(at::MISSED);
        note(block, || format!("left: its drawing missed (drawing noted of frame {})", drawn.frame));
        *done = true;
        return;
    }
    let near = Near { first: centres[0], second: centres[1].filter(|_| far >= 2) };
    let patch = match frozen(w, drawn, near, far) {
        Ok(patch) => patch,
        Err(at::NO_NEAR) => {
            // Cascade 0's draw of the frame may come in a later list.
            block.wait(at::NO_NEAR);
            return;
        }
        Err(why) => {
            count(why);
            note(block, || format!("left: {} (drawing of frame {})", name(why), drawn.frame));
            *done = true;
            return;
        }
    };
    *done = true;
    let drawing_frame = drawn.frame;
    drop(drawing);
    // The words from the far cascades' scales to the end of the offsets:
    // the near cascades' offsets between them as the title wrote them.
    let (from, to) = (36 + 4 * far, 52 + 4 * CASCADES);
    let mut out = *w;
    let n = (CASCADES - far) * 4;
    out[from..from + n].copy_from_slice(&patch[..n]);
    out[52 + 4 * far..52 + 4 * far + n].copy_from_slice(&patch[n..]);
    if out[from..to] == w[from..to] {
        count(at::ALL_LEFT);
        note(block, || "left: nothing to change".to_owned());
        return;
    }
    // Still the title's bytes there (else the title wrote the place again:
    // left alone).
    let place = block.address as usize + from * 4;
    let len = (to - from) * 4;
    let mut now = [0u8; READER];
    {
        let _read = crate::safecopy::step();
        crate::host::copy_mapped(now.as_mut_ptr(), place as *const u8, len, false);
    }
    let same = now[..len].chunks_exact(4).zip(&w[from..to]).all(|(b, w)| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) == *w);
    if !same {
        count(at::UNREAD);
        note(block, || "left: rewritten by the title".to_owned());
        return;
    }
    let bytes: Vec<u8> = out[from..to].iter().flat_map(|w| w.to_le_bytes()).collect();
    crate::watch::our_write(place, len, || {
        crate::host::write_mapped(place as *mut u8, bytes.as_ptr(), len);
    });
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    if written.len() >= BLOCKS_KEPT {
        written.remove(0);
    }
    written.push((block.address, out));
    count(at::PATCHED);
    note(block, || {
        let hex = |w: &[u32]| w.iter().map(|w| format!("{w:08x}")).collect::<Vec<_>>().join(" ");
        format!(
            "changed with the drawing of frame {drawing_frame} (age {age}), words {from}..{to} from [{}] to [{}]",
            hex(&w[from..to]),
            hex(&out[from..to])
        )
    });
    COUNTS[at::AGES].fetch_add(age, Relaxed);
    MOST_AGE.fetch_max(age, Relaxed);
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
/// else why not (a count of [`at`]). A far cascade that cannot be worked
/// out (no draw reached it, or a cut) keeps the title's words.
fn frozen(w: &[u32], drawn: &Drawn, near: Near, far: usize) -> Result<Vec<u32>, usize> {
    let first = near.first.ok_or(at::NO_NEAR)?;
    // The light's axes may turn slowly (the sun moves): not too far.
    let turned = drawn.axes.iter().zip(axes(w)).any(|(a, b)| (f(*a) - f(b)).abs() > 1e-3);
    if turned {
        return Err(at::TURNED);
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
            return Err(at::NEAR_DIFFERS);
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
    Ok(scales)
}

/// The frame line's part, whenever it is on: what was seen and changed, and
/// why not.
pub(crate) fn line(frames: f64) {
    if first_far().is_none() || frames <= 0.0 {
        return;
    }
    let c: [f64; at::N] = std::array::from_fn(|i| COUNTS[i].swap(0, Relaxed) as f64 / frames);
    let mean_age = if c[at::PATCHED] > 0.0 { c[at::AGES] / c[at::PATCHED] } else { 0.0 };
    let most_age = MOST_AGE.swap(0, Relaxed);
    tracing::info!(
        "shadows: far cascades frozen with the atlas, a frame: views bound of 480 bytes {:.0} (cascade draws' {:.0}), \
         of 656 bytes {:.0} (readers' {:.0}); readers' views {:.2} of a drawn frame, {:.2} changed ({:.2} frames after the drawing, {} at most); left: \
         no drawing \
         {:.2}, no cascade 0 draw {:.2}, cascade 1 differs {:.2}, sun turned {:.2}, too old {:.2}, its drawing missed {:.2}, nothing to change \
         {:.2}, rewritten by the title {:.2}; no atlas yet {:.2}; drawn frame waiting for its far draws {:.2}; never dealt \
         with: cascade 0 drawn after {:.2}, far draws never came {:.2}, of no sun cascade drawn (another view) {:.2}",
        c[at::SEEN_480],
        c[at::CELLS],
        c[at::SEEN_656],
        c[at::READERS],
        c[at::DRAWN],
        c[at::PATCHED],
        mean_age,
        most_age,
        c[at::NO_DRAWING],
        c[at::NO_NEAR],
        c[at::NEAR_DIFFERS],
        c[at::TURNED],
        c[at::OLD],
        c[at::MISSED],
        c[at::ALL_LEFT],
        c[at::UNREAD],
        c[at::NO_ATLAS],
        c[at::DRAWN_WAITS],
        c[at::NEVER_LATE],
        c[at::NEVER_DRAWN],
        c[at::NEVER_ALIEN]
    );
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
    // Cascade 3's draw view in the drawn frame (the same capture, file 7478).
    const DRAWN_CELL3: &[&str] = &[
        "3eb3f82c 3e13b3a9 bf6ccd59 00000000 bf6fa9f1 3d5dd366 beb1d20d 00000000 00000000 3f7cf17b 3e1dc501 00000000",
        "00000000 00000000 00000000 3f800000 3bf62ed8 00000000 00000000 00000000 00000000 3bf62ef5 00000000 00000000",
        "00000000 00000000 bb0a9adb 00000000 80000000 80000000 3f000000 3f800000 3eb3f82c bf6fa9f1 00000000 00000000",
        "3e13b3a9 3d5dd366 3f7cf17b 00000000 bf6ccd59 beb1d20d 3e1dc501 00000000 00000000 00000000 00000000 3f800000",
        "450a33d5 459af107 c13a298c 3f800000",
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

    fn drawn(view: &[u32], cell2: &Cell, cell3: Option<&Cell>) -> Drawn {
        Drawn {
            axes: axes(view),
            scales: std::array::from_fn(|i| std::array::from_fn(|k| view[36 + 4 * i + k])),
            centres: [None, None, Some(cell2.centre), cell3.map(|c| c.centre)],
            frame: 0,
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
        let p = frozen(&view, &drawn(&view, &c2, None), Near { first: Some(c0.centre), second: None }, 2).unwrap();
        // Cascade 2: scales at 0..4, offsets at 8..12.
        assert_eq!(p[..4], view[44..48]);
        for a in 0..3 {
            assert!((f(p[8 + a]) - f(view[60 + a])).abs() < 1e-6, "axis {a}");
        }
        // Cascade 3 had no draw: left as written.
        assert_eq!(p[4..8], view[48..52]);
        assert_eq!(p[12..16], view[64..68]);
        // With its draw, the title's offsets too.
        let c3 = cell(&words(DRAWN_CELL3, WRITER / 4)).unwrap();
        let p = frozen(&view, &drawn(&view, &c2, Some(&c3)), Near { first: Some(c0.centre), second: None }, 2).unwrap();
        assert_eq!(p[4..8], view[48..52]);
        for a in 0..3 {
            assert!((f(p[12 + a]) - f(view[64 + a])).abs() < 1e-6, "cascade 3, axis {a}");
        }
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
        let c3 = cell(&words(DRAWN_CELL3, WRITER / 4)).unwrap();
        let p = frozen(&view, &drawn(&first, &c2, Some(&c3)), Near { first: Some(c0.centre), second: None }, 2).unwrap();
        assert_eq!(p[..4], first[44..48]);
        assert_eq!(p[4..8], first[48..52]);
        let want = [-0.312066, -0.044116, 0.490795];
        for a in 0..3 {
            assert!((f(p[8 + a]) - want[a]).abs() < 2e-6, "axis {a}: {}", f(p[8 + a]));
        }
        assert_eq!(p[11], view[63]);
        let want = [-0.405099, -0.054395, 0.476635];
        for a in 0..3 {
            assert!((f(p[12 + a]) - want[a]).abs() < 2e-6, "cascade 3, axis {a}: {}", f(p[12 + a]));
        }
        assert_eq!(p[15], view[67]);
    }
}
