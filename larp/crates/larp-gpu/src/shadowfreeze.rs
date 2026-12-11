//! `LARP_SHADOW_FAR_FREEZE` (GTX10 pack; off by default; only with
//! `LARP_SHADOW_FAR_EVERY`): in the frames where the far cascades of the
//! sun's shadow atlas rest (not drawn, `crate::draw`), the passes that read
//! the atlas are given the far cascades' scales and offsets of the drawing
//! the atlas holds, moved by the camera's own motion since, so that what
//! they look up matches what the atlas holds. Without it the readers take
//! the cascades the title fitted anew for the frame, around another centre
//! (the shadows slide, or vanish when the depth range moved).
//!
//! What the title keeps where, read from a capture (11/12/2026, frames
//! 6445 to 7537, `LARP_DUMP_DRAW_BYTES`), for this title only:
//! - The readers (some 300 programs a frame: lighting, transparents…) read
//!   the cascades in one 656-byte constant view of a table, which the title
//!   writes on the CPU for each frame, in its graphics heap: words 0..12
//!   three rows whose columns `M` are the light's axes; for cascade `i`,
//!   scale `s_i` at word `36 + 4i` (x, y, depth, 1 / depth) and offset
//!   `o_i` at word `52 + 4i` (x, y, depth, `i`). Positions are taken from
//!   the camera: `o_i = s_i * M (C_i - cam) + c` with `c` = (0, 0, 0.5),
//!   `C_i` the cascade's centre in the world.
//! - The draws to cell `i` of the atlas read a 480-byte view: the same axes
//!   (signs aside) at words 0..12, the scale `2 s_i` at words 16 and 21 and
//!   `-s_i` in depth at word 26, (-0, -0, 0.5, 1) at words 28..32, the
//!   centre `C_i` at words 48..51.
//!
//! So a view of frame `t` looks up the far cascade `i` the atlas holds, of
//! a drawing `d`, with `s_i(d)` and
//! `o' = s_i(d) * M (C_i(d) - C_0(t)) + s_i(d) / s_0(t) * (o_0(t) - c) + c`,
//! which the capture checks to 1e-8 on drawn frames (the title's own
//! offsets).
//!
//! 6th version (11/12/2026): which drawing the atlas holds, and which frame
//! a view is of, are taken from what the card is sent, not from frame
//! numbers. The 5th took a view's frame from the frame being recorded when
//! it was first bound, and the drawing from a view of a drawn frame; the
//! capture shows the title binding views of the frame before (and of two
//! frames before, for a pass that lags) after the next frame has begun:
//! one frame in three, before a drawing, such a view was taken for a view
//! of the drawn frame and left as written, on an atlas that held an older
//! drawing (one-frame flashes of large zones, at random, seen in play).
//! Now:
//! - a draw to a far cell (its viewport says which, `crate::draw`) puts its
//!   cascade's drawing on the card at its list's submission ([`CARD`]): the
//!   card queue runs the lists in that order, so a view dealt with at the
//!   submission of a list after it is read on an atlas holding it;
//! - a draw to a near cell notes that cascade for the frame of its axes
//!   (the sun moves: the axes are a frame's own, [`FRAMES`]);
//! - a readers' view is dealt with at each submission of a list that binds
//!   it, as long as the card changes: its frame is that of its axes, its
//!   camera that frame's cascade 0; a far cascade whose drawing on the card
//!   is of its own frame keeps the title's words, the others are moved to
//!   the drawing on the card. A view whose bytes were changed and whose
//!   frame's drawing comes on the card later gets the title's words back.
//!
//! Where: both views lie in the title's graphics heap, which the card reads
//! where it is (`crate::heapfeed`, the fed heap: a table's constant view
//! there is read in the heap view, no copy of the list's). So the views are
//! seen where a bind walks a table's entries (`draw.rs` `list_entry`), and
//! the readers' bytes are changed in title memory itself (the title writes
//! the view once for its frame and never reads it back), as the layer's own
//! write that goes up to the card buffer (`crate::watch::our_write`), ahead
//! of the submission.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use crate::host::HostList;

/// The readers' view, in bytes and 32-bit words.
const READER: usize = 656;
const READER_WORDS: usize = READER / 4;
/// The view of the draws to the atlas.
const WRITER: usize = 480;

/// The cascades of the atlas.
const CASCADES: usize = 4;

/// Counts since the last line ([`line`]).
mod at {
    /// Constant views of 480 and 656 bytes seen at binds; of them the
    /// cascades' draws' views and the readers' views recognised; far
    /// cascades' drawings put on the card; readers' views met anew.
    pub(super) const SEEN_480: usize = 0;
    pub(super) const CELLS: usize = 1;
    pub(super) const FAR: usize = 2;
    pub(super) const SEEN_656: usize = 3;
    pub(super) const READERS: usize = 4;
    pub(super) const NEW: usize = 5;
    /// Readers' views, at the first submission that dealt with them: all
    /// their far cascades' drawings on the card of their own frame (left as
    /// written), changed; changed again at a later submission (the card
    /// changed between).
    pub(super) const OWN: usize = 6;
    pub(super) const PATCHED: usize = 7;
    pub(super) const AGAIN: usize = 8;
    /// Readers' views left as written: no cascade 0 draw of their frame
    /// seen (once a view: looked for again at the next submission), cascade
    /// 1's draw not agreeing, and for a far cascade: the sun turned since
    /// its drawing, half a cell or more off (a cut), no drawing on the card
    /// yet, the drawing's scale not the view's cascade's; the title's bytes
    /// changed meanwhile.
    pub(super) const NO_NEAR: usize = 9;
    pub(super) const NEAR_DIFFERS: usize = 10;
    pub(super) const TURNED: usize = 11;
    pub(super) const CUT: usize = 12;
    pub(super) const NO_CARD: usize = 13;
    pub(super) const OTHER_CELL: usize = 14;
    pub(super) const UNREAD: usize = 15;
    /// A cascade 0 draw with the axes of a frame noted, about another
    /// centre: two frames the axes do not tell apart (the sun still).
    pub(super) const SAME_AXES: usize = 16;
    /// The changed views' frames since the drawing, summed (their mean in
    /// the line).
    pub(super) const AGES: usize = 17;
    pub(super) const N: usize = 18;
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
        at::NO_NEAR => "no cascade 0 draw of its frame",
        at::NEAR_DIFFERS => "cascade 1 differs",
        at::TURNED => "sun turned",
        at::CUT => "cut",
        at::NO_CARD => "no far drawing on the card",
        at::OTHER_CELL => "the drawing's scale is not the cascade's",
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
    crate::capture::op(list, || format!("shadowfreeze: readers' view {:#x} (axes {:08x}): {}", block.address, block.axes[0], what()));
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
             (LARP_SHADOW_FAR_FREEZE, 6th version: the drawing the card holds)"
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
/// the readers' scale words of the cascade (x, y, depth, 1 / depth), its
/// centre.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Cell {
    axes: [u32; 9],
    across: f64,
    scale: [u32; 4],
    centre: [f64; 3],
}

/// The cell of a draw that reads `w` (a 480-byte view), if it is one.
fn cell(w: &[u32]) -> Option<Cell> {
    let ends = w[28] & 0x7fff_ffff == 0
        && w[29] & 0x7fff_ffff == 0
        && w[30] == 0.5f32.to_bits()
        && w[31] == 1.0f32.to_bits()
        && w[15] == 1.0f32.to_bits()
        && w[51] == 1.0f32.to_bits();
    let across = f(w[16]);
    let half = |w: u32| (f32::from_bits(w) / 2.0).to_bits();
    // Depth: `-s` in the draws' view; the readers' 4th word is `1 / s`.
    let depth = f32::from_bits(w[26]);
    let scale = [half(w[16]), half(w[21]), (-depth).to_bits(), (1.0 / -depth).to_bits()];
    (ends && across > 0.0 && across.is_finite() && depth < 0.0 && depth.is_finite())
        .then(|| Cell { axes: axes(w), across, scale, centre: [f(w[48]), f(w[49]), f(w[50])] })
}

/// A frame, as its near cascades' draws give it: its axes (the sun moves,
/// so they change from frame to frame) and its near cascades' cells.
struct Frame {
    axes: [u32; 9],
    near: [Option<Cell>; CASCADES],
}

/// The latest frames, the latest last.
static FRAMES: Mutex<Vec<Frame>> = Mutex::new(Vec::new());
const FRAMES_KEPT: usize = 16;

/// A draw to the near cell `i` (`i` below the first far one) has `c`.
fn near_drawn(i: usize, c: Cell) {
    let mut frames = FRAMES.lock().unwrap_or_else(|e| e.into_inner());
    note_near(&mut frames, i, c);
}

fn note_near(frames: &mut Vec<Frame>, i: usize, c: Cell) {
    if let Some(frame) = frames.iter_mut().rev().find(|k| k.axes == c.axes) {
        if i == 0 && frame.near[0].is_some_and(|k| k.centre != c.centre) {
            count(at::SAME_AXES);
        }
        frame.near[i] = Some(c);
        return;
    }
    if frames.len() >= FRAMES_KEPT {
        frames.remove(0);
    }
    let mut near = [None; CASCADES];
    near[i] = Some(c);
    frames.push(Frame { axes: c.axes, near });
}

/// The far cascades' drawings the card's atlas holds after the lists
/// submitted so far (a draw's cell, put there at its list's submission),
/// and how many times it changed.
static CARD: Mutex<([Option<Cell>; CASCADES], u64)> = Mutex::new(([None; CASCADES], 0));

/// At the submission of a list that draws `c` to the far cell `i`.
fn far_submitted(i: usize, c: Cell) {
    let mut card = CARD.lock().unwrap_or_else(|e| e.into_inner());
    if card.0[i] != Some(c) {
        card.0[i] = Some(c);
        card.1 += 1;
        count(at::FAR);
    }
}

thread_local! {
    /// The last far cell this thread had put on the card at a list's
    /// submission, and the list (a list binds a cell's view at many draws).
    static LAST_FAR: std::cell::Cell<Option<(usize, usize, [u32; 2])>> = const { std::cell::Cell::new(None) };
}

/// The readers' view of a frame, at its address in title memory.
struct Block {
    address: u64,
    /// As the title wrote it.
    words: [u32; READER_WORDS],
    axes: [u32; 9],
    state: Mutex<Dealt>,
    /// The list whose submission is to deal with it, if one is (`0`: none).
    list: AtomicUsize,
}

/// What became of a readers' view.
struct Dealt {
    /// Its words as title memory holds them (the title's, or ours).
    now: [u32; READER_WORDS],
    /// The card's count of changes it was dealt with under.
    card: Option<u64>,
    /// Counted in the line (at the first submission that dealt with it);
    /// waited for its frame's cascade 0 draw (counted once).
    counted: bool,
    waited: bool,
    /// The title wrote the place again: left alone.
    gone: bool,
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

/// The readers' views met lately (as the title wrote them, and as the
/// layer did).
static BLOCKS: Mutex<Vec<Arc<Block>>> = Mutex::new(Vec::new());
/// A few dozen readers' views a frame (seen in play, 11/12).
const BLOCKS_KEPT: usize = 128;

/// A bind of `list` names a table's constant view of `size` bytes at title
/// `address`, in a draw to the cell `atlas_cell` of the sun's atlas if it
/// is one:
/// a draw's view of a near cascade is noted for its frame, of a far one put
/// on the card at the list's submission; for the readers' view, a step at
/// the list's submission deals with it.
pub(crate) fn seen(list: &HostList, address: u64, size: u32, atlas_cell: Option<u32>) {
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
    let at_list = std::ptr::from_ref(list) as usize;
    if size == WRITER {
        let (Some(c), Some(i)) = (cell(&words[..WRITER / 4]), atlas_cell.map(|i| i as usize)) else {
            return;
        };
        count(at::CELLS);
        if i < far {
            near_drawn(i, c);
        } else if i < CASCADES {
            let key = (at_list, i, [c.centre[0].to_bits() as u32, c.axes[0]]);
            if LAST_FAR.with(|l| l.replace(Some(key))) != Some(key) {
                list.defer_host(move || far_submitted(i, c));
            }
        }
        return;
    }
    if !is_reader(&words) {
        return;
    }
    count(at::READERS);
    let block = {
        let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        let known = blocks.iter().find(|b| {
            b.address == address && (b.words == words || b.state.lock().unwrap_or_else(|e| e.into_inner()).now == words)
        });
        match known {
            Some(b) => b.clone(),
            None => {
                if blocks.len() >= BLOCKS_KEPT {
                    blocks.remove(0);
                }
                let b = Arc::new(Block {
                    address,
                    words,
                    axes: axes(&words),
                    state: Mutex::new(Dealt { now: words, card: None, counted: false, waited: false, gone: false }),
                    list: AtomicUsize::new(0),
                });
                blocks.push(b.clone());
                count(at::NEW);
                note_in(at_list, &b, || "first bound".to_owned());
                b
            }
        }
    };
    if block.state.lock().unwrap_or_else(|e| e.into_inner()).gone {
        return;
    }
    if block.list.swap(at_list, Relaxed) != at_list {
        list.defer_host(move || {
            block.list.store(0, Relaxed);
            submitted(&block, far);
        });
    }
}

/// At the submission of a list that binds the readers' view `block`: its
/// far cascades are given the drawings the card holds, moved to its own
/// frame's camera (its frame's own drawing: the title's words), if the
/// card changed since the last time.
fn submitted(block: &Block, far: usize) {
    let mut dealt = block.state.lock().unwrap_or_else(|e| e.into_inner());
    if dealt.gone {
        return;
    }
    let (card, changes) = *CARD.lock().unwrap_or_else(|e| e.into_inner());
    if dealt.card == Some(changes) {
        return;
    }
    let (near, age) = {
        let frames = FRAMES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(at) = frames.iter().rposition(|k| k.axes == block.axes) else {
            // Its frame's cascade 0 draw may come in a later list.
            if !dealt.waited {
                dealt.waited = true;
                count(at::NO_NEAR);
                note(block, || "waits: no cascade 0 draw of its frame".to_owned());
            }
            return;
        };
        // Frames between the drawing (the oldest far cascade's on the card)
        // and the view's.
        let age = card[far..]
            .iter()
            .flatten()
            .map(|d| frames.iter().rposition(|k| k.axes == d.axes).map_or(FRAMES_KEPT, |of| at.saturating_sub(of)))
            .max()
            .unwrap_or(0);
        (frames[at].near, age)
    };
    let first = !dealt.counted;
    dealt.counted = true;
    dealt.card = Some(changes);
    let (out, left) = match moved(&block.words, &near, &card, far) {
        Ok((out, left)) => {
            if first && let Some(why) = left {
                count(why);
                note(block, || format!("a far cascade left: {}", name(why)));
            }
            (out, left)
        }
        Err(why) => {
            if first {
                count(why);
            }
            note(block, || format!("left: {}", name(why)));
            (block.words, Some(why))
        }
    };
    if out == dealt.now {
        if first && out == block.words && left.is_none() {
            count(at::OWN);
            note(block, || "its frame's own drawing: left as written".to_owned());
        }
        return;
    }
    // The words from the far cascades' scales to the end of the offsets.
    let (from, to) = (36 + 4 * far, 52 + 4 * CASCADES);
    let place = block.address as usize + from * 4;
    let len = (to - from) * 4;
    // Still the words we know there (else the title wrote the place again:
    // left alone).
    let mut now = [0u8; READER];
    {
        let _read = crate::safecopy::step();
        crate::host::copy_mapped(now.as_mut_ptr(), place as *const u8, len, false);
    }
    let same =
        now[..len].chunks_exact(4).zip(&dealt.now[from..to]).all(|(b, w)| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) == *w);
    if !same {
        count(at::UNREAD);
        note(block, || "left: rewritten by the title".to_owned());
        dealt.gone = true;
        return;
    }
    let bytes: Vec<u8> = out[from..to].iter().flat_map(|w| w.to_le_bytes()).collect();
    crate::watch::our_write(place, len, || {
        crate::host::write_mapped(place as *mut u8, bytes.as_ptr(), len);
    });
    let before = dealt.now;
    dealt.now = out;
    if first {
        count(at::PATCHED);
        COUNTS[at::AGES].fetch_add(age as u64, Relaxed);
        MOST_AGE.fetch_max(age as u64, Relaxed);
    } else {
        count(at::AGAIN);
    }
    note(block, || {
        let hex = |w: &[u32]| w.iter().map(|w| format!("{w:08x}")).collect::<Vec<_>>().join(" ");
        format!(
            "changed{} ({} frames after the drawing), words {from}..{to} from [{}] to [{}]",
            if out == block.words { " back to the title's" } else { "" },
            age,
            hex(&before[from..to]),
            hex(&out[from..to])
        )
    });
}

/// The offsets' constant part, (0, 0, 0.5).
const C: [f64; 3] = [0.0, 0.0, 0.5];

/// Along the axes of a readers' view `w` (the columns of its three rows:
/// `M[a]` = (w[a], w[4 + a], w[8 + a])), `M[a] · d`.
fn dot(w: &[u32], a: usize, d: [f64; 3]) -> f64 {
    f(w[a]) * d[0] + f(w[4 + a]) * d[1] + f(w[8 + a]) * d[2]
}

/// Cascade `i`'s offset less its constant part, over its scale, along axis
/// `a` of a readers' view `w`: where its centre is from the camera.
fn from_camera(w: &[u32], i: usize, a: usize) -> f64 {
    (f(w[52 + 4 * i + a]) - C[a]) / f(w[36 + 4 * i + a])
}

/// The offset (x, y, depth) a readers' view `w` is to look the drawing `d`
/// of a far cascade up with, its frame's cascade 0 being `first`:
/// `o' = s_d (M (C_d - C_0) + (o_0 - c) / s_0) + c`.
fn looked_up(w: &[u32], first: &Cell, d: &Cell) -> [f64; 3] {
    let dc = [d.centre[0] - first.centre[0], d.centre[1] - first.centre[1], d.centre[2] - first.centre[2]];
    std::array::from_fn(|a| f(d.scale[a]) * (dot(w, a, dc) + from_camera(w, 0, a)) + C[a])
}

/// The words of a readers' view `w` with its far cascades moved to the
/// drawings `card` holds, the near cascades' cells of its frame being
/// `near`, and why a far cascade was left as written if one was (the last
/// reason); else why none could be (a count of [`at`]).
fn moved(
    w: &[u32; READER_WORDS],
    near: &[Option<Cell>; CASCADES],
    card: &[Option<Cell>; CASCADES],
    far: usize,
) -> Result<([u32; READER_WORDS], Option<usize>), usize> {
    let s = |i: usize, a: usize| f(w[36 + 4 * i + a]);
    let mine = |c: &Option<Cell>, i: usize| c.filter(|c| (c.across - 2.0 * s(i, 0)).abs() <= 4e-6 * c.across);
    let first = mine(&near[0], 0).ok_or(at::NO_NEAR)?;
    // The second near cascade's draw must agree with the first's (the same
    // camera).
    if far >= 2
        && let Some(second) = mine(&near[1], 1)
    {
        let d = [first.centre[0] - second.centre[0], first.centre[1] - second.centre[1], first.centre[2] - second.centre[2]];
        if (0..3).any(|a| (dot(w, a, d) - (from_camera(w, 0, a) - from_camera(w, 1, a))).abs() > 0.005) {
            return Err(at::NEAR_DIFFERS);
        }
    }
    let axes = axes(w);
    let mut out = *w;
    let mut left = None;
    for i in far..CASCADES {
        let Some(d) = card[i] else {
            left = Some(at::NO_CARD);
            continue;
        };
        if d.axes == axes {
            // Its own frame's drawing: the title's words.
            continue;
        }
        // The cell and the view's cascade must be the same, at the scale
        // the title gives it (it changes a little with the view).
        if !((d.across / (2.0 * s(i, 0))).ln().abs() < 0.2) {
            left = Some(at::OTHER_CELL);
            continue;
        }
        // The light's axes may turn slowly (the sun moves): not too far.
        if d.axes.iter().zip(axes).any(|(a, b)| (f(*a) - f(b)).abs() > 1e-3) {
            left = Some(at::TURNED);
            continue;
        }
        let o = looked_up(w, &first, &d);
        // Half a cell or more from where the title put it: a cut, not a
        // motion; left as the title wrote it.
        if (0..3).any(|a| !o[a].is_finite() || (o[a] - f(w[52 + 4 * i + a])).abs() > 0.5) {
            left = Some(at::CUT);
            continue;
        }
        out[36 + 4 * i..40 + 4 * i].copy_from_slice(&d.scale);
        for a in 0..3 {
            out[52 + 4 * i + a] = (o[a] as f32).to_bits();
        }
    }
    Ok((out, left))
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
        "shadows: far cascades frozen with the atlas (6th), a frame: views bound of 480 bytes {:.0} (cascade draws' {:.0}, \
         far drawings put on the card {:.2}), of 656 bytes {:.0} (readers' {:.0}, new {:.2}); readers' views read with their \
         own frame's far drawing {:.2}, changed {:.2} ({:.2} frames after the drawing, {} at most), changed again later {:.2}; \
         left: no cascade 0 draw of their frame {:.2}, cascade 1 differs {:.2}; a far cascade left: sun turned {:.2}, cut \
         {:.2}, no drawing on the card {:.2}, other cell {:.2}; rewritten by the title {:.2}; frames the sun's axes do not tell \
         apart {:.2}",
        c[at::SEEN_480],
        c[at::CELLS],
        c[at::FAR],
        c[at::SEEN_656],
        c[at::READERS],
        c[at::NEW],
        c[at::OWN],
        c[at::PATCHED],
        mean_age,
        most_age,
        c[at::AGAIN],
        c[at::NO_NEAR],
        c[at::NEAR_DIFFERS],
        c[at::TURNED],
        c[at::CUT],
        c[at::NO_CARD],
        c[at::OTHER_CELL],
        c[at::UNREAD],
        c[at::SAME_AXES]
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

    fn view(lines: &[&str]) -> [u32; READER_WORDS] {
        words(lines, READER_WORDS).try_into().unwrap()
    }

    fn the_cell(lines: &[&str]) -> Cell {
        cell(&words(lines, WRITER / 4)).expect("a cell's view")
    }

    fn near(c0: Cell) -> [Option<Cell>; CASCADES] {
        [Some(c0), None, None, None]
    }

    #[test]
    fn views_recognised() {
        let view = view(DRAWN_VIEW);
        assert!(is_reader(&view));
        assert!(!is_reader(&[0u32; READER_WORDS]));
        let c2 = the_cell(DRAWN_CELL2);
        assert!((c2.across - 2.0 * f(view[36 + 8])).abs() <= 4e-6 * c2.across);
        assert!(cell(&view[..WRITER / 4]).is_none());
    }

    /// A draw's view gives the readers' scale words of its cascade, to the
    /// bit (x and y halved, depth negated, and 1 / depth).
    #[test]
    fn cells_give_the_readers_scales() {
        let view = view(DRAWN_VIEW);
        for (i, lines) in [(0, DRAWN_CELL0), (2, DRAWN_CELL2), (3, DRAWN_CELL3)] {
            assert_eq!(the_cell(lines).scale[..], view[36 + 4 * i..40 + 4 * i], "cascade {i}");
        }
    }

    /// In the frame drawn, the offsets worked out from the centres are the
    /// title's own.
    #[test]
    fn drawn_frame_gives_the_titles_offsets() {
        let view = view(DRAWN_VIEW);
        let c0 = the_cell(DRAWN_CELL0);
        for (i, lines) in [(2, DRAWN_CELL2), (3, DRAWN_CELL3)] {
            let o = looked_up(&view, &c0, &the_cell(lines));
            for a in 0..3 {
                assert!((o[a] - f(view[52 + 4 * i + a])).abs() < 1e-6, "cascade {i}, axis {a}");
            }
        }
    }

    /// A view whose frame's own far drawings are on the card keeps the
    /// title's words, to the bit.
    #[test]
    fn own_frame_keeps_the_titles_words() {
        let view = view(DRAWN_VIEW);
        let card = [None, None, Some(the_cell(DRAWN_CELL2)), Some(the_cell(DRAWN_CELL3))];
        let (out, left) = moved(&view, &near(the_cell(DRAWN_CELL0)), &card, 2).unwrap();
        assert_eq!(out, view);
        assert_eq!(left, None);
    }

    /// In the next frame, which rests, cascades 2 and 3 are looked up where
    /// they were drawn, moved by the camera's motion (worked out apart from
    /// the capture: cascade 2 -0.312066, -0.044116, 0.490795; the title's
    /// offsets for that frame are -0.338048, -0.044108, 0.490169), with the
    /// drawing's scales.
    #[test]
    fn resting_frame_follows_the_drawing() {
        let first = view(DRAWN_VIEW);
        let view = view(RESTING_VIEW);
        let card = [None, None, Some(the_cell(DRAWN_CELL2)), Some(the_cell(DRAWN_CELL3))];
        let (p, left) = moved(&view, &near(the_cell(RESTING_CELL0)), &card, 2).unwrap();
        assert_eq!(left, None);
        // Words before the far cascades and after the offsets: the title's.
        assert_eq!(p[..44], view[..44]);
        assert_eq!(p[52..60], view[52..60]);
        assert_eq!(p[68..], view[68..]);
        assert_eq!(p[44..52], first[44..52]);
        let want = [-0.312066, -0.044116, 0.490795];
        for a in 0..3 {
            assert!((f(p[60 + a]) - want[a]).abs() < 2e-6, "axis {a}: {}", f(p[60 + a]));
        }
        assert_eq!(p[63], view[63]);
        let want = [-0.405099, -0.054395, 0.476635];
        for a in 0..3 {
            assert!((f(p[64 + a]) - want[a]).abs() < 2e-6, "cascade 3, axis {a}: {}", f(p[64 + a]));
        }
        assert_eq!(p[67], view[67]);
    }

    /// 6th version: the drawing a view is moved to is the one on the card,
    /// whatever frame the view was bound in. A view of the drawn frame
    /// dealt with before that frame's far drawings reach the card (the
    /// card still holding an older drawing, here the same cells under the
    /// next frame's axes) is moved to it; the 5th took it for its own
    /// frame's and left it as written. Then, with its own frame's drawings
    /// on the card, its words are the title's again.
    #[test]
    fn a_view_follows_the_drawing_on_the_card() {
        let view = view(DRAWN_VIEW);
        let resting = super::axes(&words(RESTING_VIEW, READER_WORDS));
        let older = |c: Cell| Cell { axes: resting, ..c };
        let (c2, c3) = (the_cell(DRAWN_CELL2), the_cell(DRAWN_CELL3));
        let card = [None, None, Some(older(c2)), Some(older(c3))];
        let (out, left) = moved(&view, &near(the_cell(DRAWN_CELL0)), &card, 2).unwrap();
        assert_eq!(left, None);
        assert_ne!(out, view);
        // The same centres: the title's offsets, to rounding.
        for i in 2..4 {
            for a in 0..3 {
                assert!((f(out[52 + 4 * i + a]) - f(view[52 + 4 * i + a])).abs() < 1e-6);
            }
        }
        let card = [None, None, Some(c2), Some(c3)];
        assert_eq!(moved(&view, &near(the_cell(DRAWN_CELL0)), &card, 2).unwrap().0, view);
    }

    /// Left as written: no cascade 0 of the view's frame (the near cell of
    /// another frame has another scale), a far drawing of another cascade.
    #[test]
    fn views_left_as_written() {
        let view = view(RESTING_VIEW);
        let (c2, c3) = (the_cell(DRAWN_CELL2), the_cell(DRAWN_CELL3));
        let card = [None, None, Some(c2), Some(c3)];
        assert_eq!(moved(&view, &[None; CASCADES], &card, 2).unwrap_err(), at::NO_NEAR);
        let wrong = [None, None, Some(c3), Some(c2)];
        let (out, left) = moved(&view, &near(the_cell(RESTING_CELL0)), &wrong, 2).unwrap();
        assert_eq!(out, view);
        assert_eq!(left, Some(at::OTHER_CELL));
        let none = [None; CASCADES];
        let (out, left) = moved(&view, &near(the_cell(RESTING_CELL0)), &none, 2).unwrap();
        assert_eq!(out, view);
        assert_eq!(left, Some(at::NO_CARD));
    }

    /// The near cells of a frame are noted under its axes, the latest last.
    #[test]
    fn frames_noted_by_their_axes() {
        let mut frames = Vec::new();
        let (d0, r0) = (the_cell(DRAWN_CELL0), the_cell(RESTING_CELL0));
        note_near(&mut frames, 0, d0);
        note_near(&mut frames, 0, r0);
        note_near(&mut frames, 0, d0);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].near[0], Some(d0));
        assert_eq!(frames[1].axes, r0.axes);
        for k in 0..FRAMES_KEPT as u32 {
            let mut c = d0;
            c.axes[0] = k;
            note_near(&mut frames, 0, c);
        }
        assert_eq!(frames.len(), FRAMES_KEPT);
    }
}
