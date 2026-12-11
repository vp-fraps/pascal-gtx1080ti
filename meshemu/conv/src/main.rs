//! meshemu-conv: the patch's shader converter as one self-contained exe (no Python). It needs only
//! dxcompiler.dll next to it (and uses dxil.dll there if present).
//!
//!   meshemu-conv [convert] <dump dir> <cache dir>     convert.py's job: every dumped <ms>_<ps>.pair
//!   meshemu-conv --lower16 <in.dxil> <out.dxil>        convert.py --lower16
//!   meshemu-conv --opt <in.dxil> <out.dxil>            rewrite what GTX 10-series GPUs run slowly (packed
//!       8-bit dot products of the console's neural-network passes) as plain integer math
//!   meshemu-conv precache <game dir> <out dir> [--lower16] [--jobs N]
//!       converts every mesh shader in the game's pak ahead of time, before the game ever creates its
//!       pipelines. VS-mode outputs do not depend on the pixel shader, so they are stored per mesh shader:
//!       <out>/<ms>.cs10.dxil, <ms>.vs10.dxil (written last), <ms>.meta10. A mesh shader that needs the
//!       per-pair fallback gets <ms>.blocked (the reason) and is left to `convert` once the game uses it.
//!       --lower16 also writes <out>/lower16/<id>.dxil for every other shader that needs native 16-bit
//!       ops. <out>/stamp.txt (pak size and time, converter build) skips the whole scan when unchanged.
//!   meshemu-conv lite <dump dir> <cache dir> [--set <name>] [--lite <list>] [--out <dir>] [--jobs N] [--limit N]
//!       a set of lighter corner vertex shaders (lite.rs) in <cache>/<name> (or <dir>/<name>), beside the
//!       plain ones, which stay as they are: the proxy takes a pair's from the set named in
//!       meshemu\corner-set.txt when the set has it, and the plain one otherwise.

mod dxc;
mod ir;
mod lite;
mod pak;

use dxc::Dxc;
use ir::ConvertError;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| ".".into())
}

fn err<E: std::fmt::Display>(e: E) -> ConvertError {
    ConvertError(e.to_string())
}

fn read(path: &Path) -> ir::R<Vec<u8>> {
    fs::read(path).map_err(|e| ConvertError(format!("{}: {e}", path.display())))
}

fn write(path: &Path, data: impl AsRef<[u8]>) -> ir::R<()> {
    fs::write(path, data).map_err(|e| ConvertError(format!("{}: {e}", path.display())))
}

fn with_ext(p: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}{ext}", p.display()))
}

fn env_set(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.is_empty())
}

/// Assemble with the error text shaped like dxasm.exe's ("dxasm failed:" + its stderr), as convert.py logs it.
fn assemble(dxc: &Dxc, ll: &str) -> ir::R<Vec<u8>> {
    dxc.assemble(ll).map_err(|e| ConvertError(format!("dxasm failed:\n{e}")))
}

fn disassemble(dxc: &Dxc, container: &[u8]) -> ir::R<String> {
    dxc.disassemble(container).map_err(|e| ConvertError(format!("dxc -dumpbin failed:\n{e}")))
}

/// convert.py's first-line summary of a failed VS-mode attempt.
fn vs_mode_why(e: &ConvertError) -> String {
    let s = e.0.trim();
    if s.contains("validation failed") {
        let errs: Vec<&str> = s.lines().filter(|l| l.contains("error")).map(str::trim).collect();
        return format!("VS validation: {}", errs.join(" | ").chars().take(300).collect::<String>());
    }
    s.lines().next().map_or("VS conversion failed".into(), str::to_string)
}

// ------------------------------------------------------------------------------------------------
// convert: the dumped pairs (convert.py main)
// ------------------------------------------------------------------------------------------------

fn convert_pair(dxc: &Dxc, dump: &Path, cache: &Path, ms: &str, ps: &str) -> ir::R<String> {
    let pair = format!("{ms}_{ps}");
    let vs_out = cache.join(format!("{pair}.vs10.dxil"));
    if vs_out.exists() {
        return Ok(String::new());
    }
    let (ps_inputs, ps_ll) = if ps != "none" {
        // The pixel shader as the proxy will run it: without barycentrics on GPUs that lack them (the inputs
        // read per corner become interpolated ones, so the VS declares them that way too).
        let ll = ir::remove_barycentrics(&disassemble(dxc, &read(&dump.join(format!("{ps}.ps.dxil")))?)?)?;
        (Some(ir::ps_inputs(&ll)), Some(ll))
    } else {
        (None, None)
    };
    let ms_ll = ir::lower_native16(&disassemble(dxc, &read(&dump.join(format!("{ms}.ms.dxil")))?)?)?;
    // MESHEMU_EXACT: multiply-adds as a multiply and an add (ir::unfuse_mad), in every conversion alike. An
    // experiment that did not hold (run 2026-11-29, GTX 1070): with them the title's depth pass and its colour
    // pass, two mesh shaders, no longer agreed on some surfaces (asphalt black) where with FMad they do. A cache
    // holds one kind or the other.
    let ms_ll = if env_set("MESHEMU_EXACT") { ir::unfuse_mad(&ms_ll) } else { ms_ll };
    let tmp = with_ext(&vs_out, ".tmp");

    // VS mode: index-only CS + the mesh shader itself as the VS. Falls back to the v5 scheme when the shader
    // does not qualify or the VS does not link.
    let mut why = if env_set("MESHEMU_NO_VS_MODE") { Some("disabled".to_string()) } else { ir::vs_mode_blocker(&ms_ll)? };
    if why.is_none() {
        let attempt = || -> ir::R<Vec<u8>> {
            let vs_ll = ir::convert_ms_to_vs(&ms_ll)?;
            write(&cache.join(format!("{pair}.vs10.ll")), &vs_ll)?;
            let vs = assemble(dxc, &vs_ll)?;
            if let Some(ps_ll) = &ps_ll {
                let problems = ir::check_linkage(&disassemble(dxc, &vs)?, ps_ll);
                if !problems.is_empty() {
                    return Err(ConvertError(format!("VS/PS linkage mismatch: {}", problems.join("; "))));
                }
            }
            Ok(vs)
        };
        match attempt() {
            Ok(vs) => write(&tmp, vs)?,
            Err(e) => why = Some(vs_mode_why(&e)),
        }
    }
    let vs_mode = why.is_none();
    let taken = vs_mode && !ir::divergent_wave_reads(&ms_ll).is_empty();

    let (cs_ll, meta, outputs) = ir::convert_ms(&ms_ll, ps_inputs.as_deref(), vs_mode)?;
    write(&cache.join(format!("{pair}.cs10.ll")), &cs_ll)?;
    write(&cache.join(format!("{pair}.cs10.dxil")), assemble(dxc, &cs_ll)?)?;

    if !vs_mode {
        let hlsl_path = cache.join(format!("{pair}.vs10.hlsl"));
        let hlsl = ir::gen_vs(&meta, &outputs, ps_inputs.as_deref())?;
        write(&hlsl_path, &hlsl)?;
        let mut vs = dxc.compile(&hlsl, &hlsl_path.to_string_lossy(), "vs_6_6", &["-O3"])
            .map_err(|e| ConvertError(format!("dxc failed:\n{e}")))?;
        if let Some(ps_ll) = &ps_ll {
            let vs_ll = disassemble(dxc, &vs)?;
            if !ir::check_linkage(&vs_ll, ps_ll).is_empty() {
                // DXC packed the outputs its own way: put each where the pixel shader reads it.
                let repacked = ir::repack_vs_outputs(&vs_ll, ps_ll)?;
                write(&cache.join(format!("{pair}.vs10.ll")), &repacked)?;
                vs = assemble(dxc, &repacked)?;
                let problems = ir::check_linkage(&disassemble(dxc, &vs)?, ps_ll);
                if !problems.is_empty() {
                    return Err(ConvertError(format!("VS/PS linkage mismatch after repacking: {}", problems.join("; "))));
                }
            }
        }
        write(&tmp, vs)?;
    }
    write(&cache.join(format!("{pair}.meta10")), meta.file())?;
    fs::rename(&tmp, &vs_out).map_err(err)?; // last: its presence marks the pair as converted
    Ok(if vs_mode {
        format!("  {pair}: VS mode (mesh shader as vertex shader, index-only CS), maxGroups {}{}", meta.max_groups,
                if taken { " [per-thread wave reads taken as uniform]" } else { "" })
    } else {
        format!("  {pair}: fallback ({}): {}B/vertex, maxGroups {}", why.unwrap(), meta.vertex_bytes, meta.max_groups)
    })
}

fn convert_main(dump: &Path, cache: &Path) -> Result<(), String> {
    fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let dxc = Dxc::load(&exe_dir())?;
    let mut pairs: Vec<String> = fs::read_dir(dump).map_err(|e| format!("{}: {e}", dump.display()))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".pair").map(String::from))
        .collect();
    pairs.sort();
    // meshemu\corner.txt (next to tools\): the corner VS of each pair too (ABI v11).
    let corner = exe_dir().join("..").join("corner.txt").exists() || env_set("MESHEMU_CORNER");
    let (mut ok, mut fail) = (0, 0);
    for pair in pairs {
        let parts: Vec<&str> = pair.split('_').collect();
        if parts.len() > 2 {
            println!("skip {pair}: amplification shader");
            fail += 1;
            continue;
        }
        match guarded(|| convert_pair(&dxc, dump, cache, parts[0], parts[1])) {
            Ok(line) => {
                if !line.is_empty() {
                    println!("{line}");
                }
                ok += 1;
                if corner {
                    match guarded(|| corner_pair(&dxc, dump, cache, cache, parts[0], parts[1])) {
                        Ok(line) if line.is_empty() => {}
                        Ok(line) => println!("{line}"),
                        Err(e) => println!("FAIL corner {pair}: {e}"),
                    }
                }
            }
            Err(e) => {
                println!("FAIL {pair}: {e}");
                fail += 1;
            }
        }
    }
    println!("{ok} converted, {fail} failed");
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// corner (ABI v11): the mesh shader as a vertex shader per primitive corner, beside the v10 outputs
// ------------------------------------------------------------------------------------------------

/// The corner conversion's revision: outputs and refusals of another revision are made again.
// 2: multiply-adds exact (ir::unfuse_mad), an experiment; 3: as the mesh shader has them again.
const CORNER_REV: u32 = 3;

/// <pair>.cv11.dxil and <pair>.meta11 (in `out`) for a pair that `cache` holds a VS mode conversion of, or
/// <pair>.cv11.no with the reason. Empty when there was nothing to do.
fn corner_pair(dxc: &Dxc, dump: &Path, cache: &Path, out: &Path, ms: &str, ps: &str) -> ir::R<String> {
    let pair = format!("{ms}_{ps}");
    let cv = out.join(format!("{pair}.cv11.dxil"));
    let no = out.join(format!("{pair}.cv11.no"));
    let meta11 = out.join(format!("{pair}.meta11"));
    let rev = format!("rev {CORNER_REV}");
    let current = |p: &Path| fs::read_to_string(p).is_ok_and(|t| t.trim_end().ends_with(&rev) || t.starts_with(&rev));
    if (cv.exists() && current(&meta11)) || current(&no) {
        return Ok(String::new());
    }
    // Only beside a finished v10 conversion in VS mode (its vertices do not go through scratch).
    let Ok(meta) = fs::read_to_string(cache.join(format!("{pair}.meta10"))) else { return Ok(String::new()) };
    if !cache.join(format!("{pair}.vs10.dxil")).exists() {
        return Ok(String::new());
    }
    let refuse = |why: String| -> ir::R<String> {
        write(&no, format!("{rev}: {why}\n"))?;
        Ok(format!("  {pair}: no corner VS ({})", why.lines().next().unwrap_or("")))
    };
    if meta.split_whitespace().nth(2) != Some("0") {
        return refuse("not a VS mode pair".into());
    }
    let ms_ll = ir::lower_native16(&disassemble(dxc, &read(&dump.join(format!("{ms}.ms.dxil")))?)?)?;
    let ms_ll = if env_set("MESHEMU_EXACT") { ir::unfuse_mad(&ms_ll) } else { ms_ll };
    if let Some(why) = ir::corner_blocker(&ms_ll)? {
        return refuse(why);
    }
    let attempt = || -> ir::R<(Vec<u8>, ir::CornerMeta)> {
        let (ll, meta) = ir::convert_ms_to_corner_vs(&ms_ll)?;
        if env_set("MESHEMU_CORNER_LL") {
            write(&out.join(format!("{pair}.cv11.ll")), &ll)?;
        }
        let vs = match assemble(dxc, &ll) {
            Ok(vs) => vs,
            Err(e) => {
                // Kept for whoever reads the refusal.
                let _ = write(&out.join(format!("{pair}.cv11.bad.ll")), &ll);
                return Err(e);
            }
        };
        if ps != "none" {
            let ps_ll = ir::remove_barycentrics(&disassemble(dxc, &read(&dump.join(format!("{ps}.ps.dxil")))?)?)?;
            let problems = ir::check_linkage(&disassemble(dxc, &vs)?, &ps_ll);
            if !problems.is_empty() {
                return Err(ConvertError(format!("VS/PS linkage mismatch: {}", problems.join("; "))));
            }
        }
        Ok((vs, meta))
    };
    match attempt() {
        Ok((vs, meta)) => {
            let tmp = with_ext(&cv, ".tmp");
            write(&tmp, vs)?;
            fs::rename(&tmp, &cv).map_err(err)?;
            // Last: the proxy takes the corner VS once its meta is there.
            write(&meta11, format!("{} {} {} {rev}\n", meta.verts, meta.threads, meta.max_prims))?;
            Ok(format!("  {pair}: corner VS, {} vertices a group", meta.verts))
        }
        Err(e) => {
            let first = vs_mode_why(&e);
            refuse(format!("{first}\n{}", e.0))
        }
    }
}

/// The corner pass over every dumped pair (the first `limit`), on `jobs` threads.
fn corner_main(dump: &Path, cache: &Path, out: &Path, jobs: usize, limit: usize) -> Result<(), String> {
    let t0 = Instant::now();
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut pairs: Vec<String> = fs::read_dir(dump).map_err(|e| format!("{}: {e}", dump.display()))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".pair").map(String::from))
        .filter(|p| p.split('_').count() == 2)
        .collect();
    pairs.sort();
    pairs.truncate(limit);
    let next = AtomicUsize::new(0);
    let (made, refused, failed) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let load_err = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1).min(pairs.len().max(1)) {
            s.spawn(|| {
                let dxc = match Dxc::load(&exe_dir()) {
                    Ok(d) => d,
                    Err(e) => {
                        *load_err.lock().unwrap() = Some(e);
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(pair) = pairs.get(i) else { return };
                    let (ms, ps) = pair.split_once('_').unwrap();
                    match guarded(|| corner_pair(&dxc, dump, cache, out, ms, ps)) {
                        Ok(line) if line.is_empty() => {}
                        Ok(line) => {
                            if line.contains(": corner VS") { &made } else { &refused }.fetch_add(1, Ordering::Relaxed);
                            println!("{line}");
                        }
                        Err(e) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            println!("FAIL corner {pair}: {e}");
                        }
                    }
                }
            });
        }
    });
    if let Some(e) = load_err.lock().unwrap().take() {
        return Err(e);
    }
    println!("corner: {} made, {} refused, {} failed of {} pairs in {:.1} s", made.load(Ordering::Relaxed),
             refused.load(Ordering::Relaxed), failed.load(Ordering::Relaxed), pairs.len(), t0.elapsed().as_secs_f64());
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// lite: a set of lighter corner vertex shaders beside the plain ones
// ------------------------------------------------------------------------------------------------

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

#[derive(Default)]
struct LiteTotals {
    /// Pairs: with a lighter shader made for them, with one made for another pair of the same mesh shader,
    /// refused (the plain one stays), without a plain conversion to lighten, done by an earlier run.
    made: AtomicUsize,
    same: AtomicUsize,
    refused: AtomicUsize,
    no_plain: AtomicUsize,
    done: AtomicUsize,
    /// Refusals by cause: the validator, the comparison with the plain shader, anything else.
    invalid: AtomicUsize,
    differs: AtomicUsize,
    /// Over the shaders made: instructions and loads of the mesh shader's body, of each copy, taken from
    /// the first copy; output components stored as zero; corners compared, and those of a drawn triangle;
    /// shaders none of whose compared corners was drawn.
    counts: [AtomicUsize; 9],
    corners: AtomicUsize,
    drawn: AtomicUsize,
    undrawn: AtomicUsize,
    /// What the compared corners ran (lite::Checked::ran), not drawn then drawn.
    ran: [AtomicUsize; 8],
}

/// What one mesh shader's pairs get: (pixel shader, line for the log).
fn lite_ms(dxc: &Dxc, dump: &Path, cache: &Path, set: &Path, lite: &lite::Lite, ms: &str, pss: &[String], tot: &LiteTotals) -> ir::R<Vec<String>> {
    let rev = format!("rev {CORNER_REV} lite {}", lite::LITE_REV);
    let plain_rev = format!("rev {CORNER_REV}");
    let mut lines = vec![];
    let mut ms_ll: Option<String> = None;
    // (which outputs are read, the plain shader) -> the lighter one, or why there is none.
    let mut memo: Vec<((String, u64), Result<(Vec<u8>, String), String>)> = vec![];
    for ps in pss {
        let pair = format!("{ms}_{ps}");
        let cv = set.join(format!("{pair}.cv11.dxil"));
        let no = set.join(format!("{pair}.cv11.no"));
        let meta11 = set.join(format!("{pair}.meta11"));
        let current = |p: &Path, rev: &str| fs::read_to_string(p).is_ok_and(|t| t.trim_end().ends_with(rev) || t.starts_with(rev));
        if (cv.exists() && current(&meta11, &rev)) || current(&no, &rev) {
            tot.done.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let plain_meta = fs::read_to_string(cache.join(format!("{pair}.meta11"))).unwrap_or_default();
        let plain = fs::read(cache.join(format!("{pair}.cv11.dxil"))).unwrap_or_default();
        if plain.is_empty() || !plain_meta.trim_end().ends_with(&plain_rev) {
            tot.no_plain.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let _ = fs::remove_file(&meta11);
        let _ = fs::remove_file(&no);
        if ms_ll.is_none() {
            let ll = ir::lower_native16(&disassemble(dxc, &read(&dump.join(format!("{ms}.ms.dxil")))?)?)?;
            ms_ll = Some(if env_set("MESHEMU_EXACT") { ir::unfuse_mad(&ll) } else { ll });
        }
        let ms_ll = ms_ll.as_deref().unwrap();
        let attempt = |memo: &Vec<((String, u64), Result<(Vec<u8>, String), String>)>|
                       -> ir::R<((String, u64), Result<(Vec<u8>, String), String>, bool)> {
            // Which outputs this pair reads.
            let keep = if ps == "none" {
                if lite.depth { ir::corner_keep(ms_ll, None) } else { None }
            } else if lite.ps {
                let ps_ll = ir::remove_barycentrics(&disassemble(dxc, &read(&dump.join(format!("{ps}.ps.dxil")))?)?)?;
                ir::corner_keep(ms_ll, Some(&ps_ll))
            } else {
                None
            };
            let mut key: Vec<(i64, i64)> = keep.as_ref().map_or(vec![], |k| k.iter().copied().collect());
            key.sort_unstable();
            let key = (if keep.is_some() { format!("{key:?}") } else { "all".into() }, fnv(&plain) ^ plain.len() as u64);
            if let Some((_, r)) = memo.iter().find(|(k, _)| *k == key) {
                return Ok((key, r.clone(), true));
            }
            let make = || -> ir::R<(Vec<u8>, String)> {
                let (ll, meta, n) = ir::convert_ms_to_corner_vs_lite(ms_ll, lite, keep.as_ref())?;
                if env_set("MESHEMU_CORNER_LL") {
                    write(&set.join(format!("{pair}.cv11.ll")), &ll)?;
                }
                let want = format!("{} {} {} ", meta.verts, meta.threads, meta.max_prims);
                if !plain_meta.starts_with(&want) {
                    return Err(ConvertError(format!("its draw ({}) is not the plain one's ({})", want.trim(), plain_meta.trim())));
                }
                let vs = match assemble(dxc, &ll) {
                    Ok(vs) => vs,
                    Err(e) => {
                        let _ = write(&set.join(format!("{pair}.cv11.bad.ll")), &ll);
                        return Err(e);
                    }
                };
                // Both as the validator left them: what the game runs now against what it would run.
                let (plain_ll, lite_ll) = (disassemble(dxc, &plain)?, disassemble(dxc, &vs)?);
                let zeroed: std::collections::HashSet<(i64, i64)> = match &keep {
                    Some(k) => ir::corner_outputs(ms_ll).into_iter().filter(|c| !k.contains(c)).collect(),
                    None => Default::default(),
                };
                let checked = match lite::check(&plain_ll, &lite_ll, &zeroed, (meta.verts / 3) as u32) {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = write(&set.join(format!("{pair}.cv11.bad.ll")), &ll);
                        return Err(e);
                    }
                };
                for (k, v) in [n.body.0, n.body.1, n.first.0, n.first.1, n.second.0, n.second.1, n.shared.0, n.shared.1, n.zeroed].into_iter().enumerate() {
                    tot.counts[k].fetch_add(v, Ordering::Relaxed);
                }
                tot.corners.fetch_add(checked.corners, Ordering::Relaxed);
                tot.drawn.fetch_add(checked.drawn, Ordering::Relaxed);
                if checked.drawn == 0 {
                    tot.undrawn.fetch_add(1, Ordering::Relaxed);
                }
                for (k, n) in checked.ran.iter().flatten().enumerate() {
                    tot.ran[k].fetch_add(*n, Ordering::Relaxed);
                }
                Ok((vs, format!("body {}/{} first {}/{} second {}/{} shared {}/{} zeroed {} checked {}/{}", n.body.0, n.body.1,
                                n.first.0, n.first.1, n.second.0, n.second.1, n.shared.0, n.shared.1, n.zeroed, checked.drawn, checked.corners)))
            };
            let r = guarded(make).map_err(|e| e.0);
            Ok((key, r, false))
        };
        let (key, r, again) = attempt(&memo)?;
        match &r {
            Ok((vs, what)) => {
                let tmp = with_ext(&cv, ".tmp");
                write(&tmp, vs)?;
                fs::rename(&tmp, &cv).map_err(err)?;
                // Last: the proxy takes the set's shader once its meta is there.
                let draw: Vec<&str> = plain_meta.split_whitespace().take(3).collect();
                write(&meta11, format!("{} {rev}\n", draw.join(" ")))?;
                if again { &tot.same } else { &tot.made }.fetch_add(1, Ordering::Relaxed);
                lines.push(format!("  {pair}: lite{}, {what}", if again { " (as another pair's)" } else { "" }));
            }
            Err(why) => {
                write(&no, format!("{rev}: {why}\n"))?;
                tot.refused.fetch_add(1, Ordering::Relaxed);
                if !again {
                    if why.contains("validation failed") || why.contains("dxasm failed") {
                        tot.invalid.fetch_add(1, Ordering::Relaxed);
                    } else if why.starts_with("check: corner") {
                        tot.differs.fetch_add(1, Ordering::Relaxed);
                    }
                }
                lines.push(format!("  {pair}: no lite ({})", vs_mode_why(&ConvertError(why.clone()))));
            }
        }
        if !again {
            memo.push((key, r));
        }
    }
    Ok(lines)
}

/// `lite`: the set `name` of lighter corner vertex shaders, in <out>/<name>, for every dumped pair the
/// cache holds a plain one of (the first `limit` mesh shaders), on `jobs` threads. The plain ones are only
/// read. What a set is made with is written in its set.txt; a set made with something else is left alone.
fn lite_main(dump: &Path, cache: &Path, out: &Path, name: &str, list: Option<&str>, jobs: usize, limit: usize) -> Result<(), String> {
    let t0 = Instant::now();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!("set name '{name}': letters, digits, - and _ only"));
    }
    let lite = match list.map(str::to_string).or_else(|| std::env::var("MESHEMU_LITE").ok().filter(|v| !v.is_empty())) {
        Some(l) => lite::Lite::parse(&l)?,
        None => lite::Lite::DEFAULT,
    };
    let set = out.join(name);
    fs::create_dir_all(&set).map_err(|e| e.to_string())?;
    let stamp = format!("lite {}: {}{}", lite::LITE_REV, lite.list(), if env_set("MESHEMU_EXACT") { " exact" } else { "" });
    match fs::read_to_string(set.join("set.txt")) {
        Ok(t) if t.trim() == stamp => {}
        Ok(t) => return Err(format!("the set {} was made with \"{}\", not \"{stamp}\": another name, or delete it first", set.display(), t.trim())),
        Err(_) => fs::write(set.join("set.txt"), format!("{stamp}\n")).map_err(|e| e.to_string())?,
    }
    let mut pairs: Vec<String> = fs::read_dir(dump).map_err(|e| format!("{}: {e}", dump.display()))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".pair").map(String::from))
        .filter(|p| p.split('_').count() == 2)
        .collect();
    pairs.sort();
    // One job a mesh shader: its pairs mostly share one lighter shader.
    let mut groups: Vec<(String, Vec<String>)> = vec![];
    for p in &pairs {
        let (ms, ps) = p.split_once('_').unwrap();
        match groups.last_mut() {
            Some((m, pss)) if m == ms => pss.push(ps.to_string()),
            _ => groups.push((ms.to_string(), vec![ps.to_string()])),
        }
    }
    groups.truncate(limit);
    let npairs: usize = groups.iter().map(|g| g.1.len()).sum();
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    let tot = LiteTotals::default();
    let load_err = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1).min(groups.len().max(1)) {
            s.spawn(|| {
                let dxc = match Dxc::load(&exe_dir()) {
                    Ok(d) => d,
                    Err(e) => {
                        *load_err.lock().unwrap() = Some(e);
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((ms, pss)) = groups.get(i) else { return };
                    match guarded(|| lite_ms(&dxc, dump, cache, &set, &lite, ms, pss, &tot)) {
                        Ok(lines) => {
                            if !lines.is_empty() {
                                println!("{}", lines.join("\n"));
                            }
                        }
                        Err(e) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            println!("FAIL lite {ms}: {e}");
                        }
                    }
                }
            });
        }
    });
    if let Some(e) = load_err.lock().unwrap().take() {
        return Err(e);
    }
    let g = |a: &AtomicUsize| a.load(Ordering::Relaxed);
    let c: Vec<usize> = tot.counts.iter().map(g).collect();
    println!("lite {} ({}): {} pairs of {} mesh shaders in {:.1} s", name, lite.list(), npairs, groups.len(), t0.elapsed().as_secs_f64());
    println!("  pairs: {} made, {} as another pair's, {} refused (plain stays), {} without a plain corner VS, {} done before, {} mesh shaders failed",
             g(&tot.made), g(&tot.same), g(&tot.refused), g(&tot.no_plain), g(&tot.done), g(&failed));
    println!("  refusals of shaders made: {} by the validator, {} by the comparison with the plain shader", g(&tot.invalid), g(&tot.differs));
    println!("  shaders made, instructions/loads: body {}/{}, first copy {}/{}, second copy {}/{} with {}/{} more taken from the first; {} output components stored as zero",
             c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8]);
    println!("  compared with the plain shaders: {} corners, {} of drawn triangles; {} shaders with none drawn", g(&tot.corners), g(&tot.drawn), g(&tot.undrawn));
    let r: Vec<usize> = tot.ran.iter().map(g).collect();
    let per = |n: usize, d: usize| if d == 0 { 0.0 } else { n as f64 / d as f64 };
    let (dead, live) = (g(&tot.corners) - g(&tot.drawn), g(&tot.drawn));
    println!("  ran per corner as written, instructions/loads: not drawn {:.0}/{:.1} plain, {:.0}/{:.1} lite; drawn {:.0}/{:.1} plain, {:.0}/{:.1} lite",
             per(r[0], dead), per(r[1], dead), per(r[2], dead), per(r[3], dead), per(r[4], live), per(r[5], live), per(r[6], live), per(r[7], live));
    Ok(())
}

/// `all`: every dumped pair converted into `out` (a new cache directory) on `jobs` threads, the v10
/// conversion and then the corner one beside it. For making a whole cache again, with other settings
/// (MESHEMU_EXACT), while the one in use stays as it is.
fn all_main(dump: &Path, out: &Path, jobs: usize, limit: usize) -> Result<(), String> {
    let t0 = Instant::now();
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut pairs: Vec<String> = fs::read_dir(dump).map_err(|e| format!("{}: {e}", dump.display()))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".pair").map(String::from))
        .filter(|p| p.split('_').count() == 2)
        .collect();
    pairs.sort();
    pairs.truncate(limit);
    let next = AtomicUsize::new(0);
    let (made, corners, failed) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let load_err = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1).min(pairs.len().max(1)) {
            s.spawn(|| {
                let dxc = match Dxc::load(&exe_dir()) {
                    Ok(d) => d,
                    Err(e) => {
                        *load_err.lock().unwrap() = Some(e);
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(pair) = pairs.get(i) else { return };
                    let (ms, ps) = pair.split_once('_').unwrap();
                    match guarded(|| convert_pair(&dxc, dump, out, ms, ps)) {
                        Ok(_) => {
                            made.fetch_add(1, Ordering::Relaxed);
                            match guarded(|| corner_pair(&dxc, dump, out, out, ms, ps)) {
                                Ok(line) if line.contains(": corner VS") => {
                                    corners.fetch_add(1, Ordering::Relaxed);
                                }
                                Ok(_) => {}
                                Err(e) => println!("FAIL corner {pair}: {e}"),
                            }
                        }
                        Err(e) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            println!("FAIL {pair}: {e}");
                        }
                    }
                    let done = made.load(Ordering::Relaxed) + failed.load(Ordering::Relaxed);
                    if done % 500 == 0 {
                        println!("  {done} of {} pairs, {:.0} s", pairs.len(), t0.elapsed().as_secs_f64());
                    }
                }
            });
        }
    });
    if let Some(e) = load_err.lock().unwrap().take() {
        return Err(e);
    }
    println!("all: {} converted ({} with a corner VS), {} failed of {} pairs in {:.1} s{}", made.load(Ordering::Relaxed),
             corners.load(Ordering::Relaxed), failed.load(Ordering::Relaxed), pairs.len(), t0.elapsed().as_secs_f64(),
             if env_set("MESHEMU_EXACT") { ", multiply-adds exact" } else { "" });
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// --lower16 (convert.py --lower16)
// ------------------------------------------------------------------------------------------------

/// --lower16 also removes barycentrics: the proxy sends every shader the GPU rejects for either feature here.
fn lower16(dxc: &Dxc, container: &[u8], dst: &Path) -> ir::R<()> {
    let ll = ir::lower_native16(&ir::remove_barycentrics(&disassemble(dxc, container)?)?)?;
    write(&with_ext(dst, ".ll"), &ll)?;
    let tmp = with_ext(dst, ".tmp");
    write(&tmp, assemble(dxc, &ll)?)?;
    fs::rename(&tmp, dst).map_err(err)
}

/// --opt: the packed 8-bit dot products written out (ir::expand_dot4); bit-exact, much faster on Pascal.
fn opt(dxc: &Dxc, container: &[u8], dst: &Path) -> ir::R<()> {
    let ll = ir::expand_dot4(&disassemble(dxc, container)?)?;
    let tmp = with_ext(dst, ".tmp");
    write(&tmp, assemble(dxc, &ll)?)?;
    fs::rename(&tmp, dst).map_err(err)
}

// ------------------------------------------------------------------------------------------------
// precache: every mesh shader in the game's pak
// ------------------------------------------------------------------------------------------------

fn precache_ms(dxc: &Dxc, container: &[u8], out: &Path, id: &str) -> ir::R<Result<u64, String>> {
    let ms_ll = ir::lower_native16(&disassemble(dxc, container)?)?;
    let ms_ll = if env_set("MESHEMU_EXACT") { ir::unfuse_mad(&ms_ll) } else { ms_ll };
    if let Some(why) = ir::vs_mode_blocker(&ms_ll)? {
        return Ok(Err(why));
    }
    let vs = match ir::convert_ms_to_vs(&ms_ll).and_then(|ll| assemble(dxc, &ll)) {
        Ok(vs) => vs,
        // The whole error on one line: unlike convert.py's log, .blocked is read to find out why.
        Err(e) => {
            let lines: Vec<&str> = e.0.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            return Ok(Err(lines.join(" | ").chars().take(400).collect()));
        }
    };
    let (cs_ll, meta, _) = ir::convert_ms(&ms_ll, None, true)?;
    write(&out.join(format!("{id}.cs10.dxil")), assemble(dxc, &cs_ll)?)?;
    write(&out.join(format!("{id}.meta10")), meta.file())?;
    let vs_out = out.join(format!("{id}.vs10.dxil"));
    let tmp = with_ext(&vs_out, ".tmp");
    write(&tmp, &vs)?;
    fs::rename(&tmp, &vs_out).map_err(err)?; // last: its presence marks the shader as converted
    Ok(Ok(meta.max_groups as u64))
}

/// Runs f, turning a panic (a converter bug on an unexpected shader) into an error for that shader only.
fn guarded<T>(f: impl FnOnce() -> ir::R<T>) -> ir::R<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let msg = p.downcast_ref::<&str>().map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        Err(ConvertError(format!("converter panic: {msg}")))
    })
}

fn file_stamp(p: &Path) -> String {
    match fs::metadata(p) {
        Ok(m) => {
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            format!("{} {t}", m.len())
        }
        Err(_) => "missing".into(),
    }
}

enum Job {
    Mesh(String, Vec<u8>),
    Lower16(String, Vec<u8>),
}

#[derive(Default)]
struct Stats {
    vs_mode: usize,
    blocked: Vec<(String, String)>,
    failed: Vec<(String, String)>,
    lowered: usize,
}

fn precache_main(game: &Path, out: &Path, want_lower16: bool, jobs: usize) -> Result<(), String> {
    let t0 = Instant::now();
    let root = pak::find_game_root(game).ok_or_else(|| format!("no {} above {}", pak::PAK, game.display()))?;
    fs::create_dir_all(out.join("lower16")).map_err(|e| e.to_string())?;
    let tool = format!("meshemu-conv {} abi10 exe {}", env!("CARGO_PKG_VERSION"),
                       std::env::current_exe().map_or("?".into(), |p| file_stamp(&p)));
    let stamp = format!("{tool}\npak {}\nlower16 {want_lower16}\n", file_stamp(&root.join(pak::PAK)));
    let stamp_path = out.join("stamp.txt");
    let old = fs::read_to_string(&stamp_path).unwrap_or_default();
    if old == stamp {
        println!("precache up to date");
        return Ok(());
    }
    if old.lines().next() != Some(tool.as_str()) {
        // A different converter build: its outputs may differ, so start over.
        let mut removed = 0;
        for dir in [out.to_path_buf(), out.join("lower16")] {
            for e in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
                if e.path().is_file() && fs::remove_file(e.path()).is_ok() {
                    removed += 1;
                }
            }
        }
        if removed > 0 {
            println!("converter changed: removed {removed} old precache files");
        }
    }

    let shaders = pak::shaders(&root)?;
    let mut seen = std::collections::HashSet::new();
    let (mut todo, mut have, mut mesh) = (Vec::new(), 0, 0);
    for c in shaders {
        let id = pak::shader_id(&c);
        if !seen.insert(id.clone()) {
            continue;
        }
        let (kind, flags) = pak::classify(&c);
        if kind == Some(pak::KIND_MS) {
            mesh += 1;
            if out.join(format!("{id}.vs10.dxil")).exists() || out.join(format!("{id}.blocked")).exists() {
                have += 1;
            } else {
                todo.push(Job::Mesh(id, c));
            }
        } else if want_lower16 && flags & pak::NEEDS_NATIVE16 != 0 {
            if !out.join("lower16").join(format!("{id}.dxil")).exists() {
                todo.push(Job::Lower16(id, c));
            }
        }
    }
    println!("{} unique shaders in the pak, {mesh} mesh shaders ({have} already done), {} to convert",
             seen.len(), todo.len());

    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let stats = Mutex::new(Stats::default());
    let total = todo.len();
    let load_err = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1).min(total.max(1)) {
            s.spawn(|| {
                let dxc = match Dxc::load(&exe_dir()) {
                    Ok(d) => d,
                    Err(e) => {
                        *load_err.lock().unwrap() = Some(e);
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = todo.get(i) else { break };
                    match job {
                        Job::Mesh(id, c) => {
                            let r = guarded(|| precache_ms(&dxc, c, out, id));
                            let mut st = stats.lock().unwrap();
                            match r {
                                Ok(Ok(_)) => st.vs_mode += 1,
                                Ok(Err(why)) => {
                                    let _ = fs::write(out.join(format!("{id}.blocked")), format!("{why}\n"));
                                    st.blocked.push((id.clone(), why));
                                }
                                Err(e) => {
                                    let _ = fs::write(out.join(format!("{id}.blocked")), format!("FAIL {e}\n"));
                                    st.failed.push((id.clone(), e.0));
                                }
                            }
                        }
                        Job::Lower16(id, c) => {
                            let r = guarded(|| lower16(&dxc, c, &out.join("lower16").join(format!("{id}.dxil"))));
                            let mut st = stats.lock().unwrap();
                            match r {
                                Ok(()) => st.lowered += 1,
                                Err(e) => st.failed.push((format!("lower16 {id}"), e.0)),
                            }
                        }
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if d % 250 == 0 || d == total {
                        println!("{d}/{total} shaders");
                    }
                }
            });
        }
    });
    if let Some(e) = load_err.into_inner().unwrap() {
        return Err(e);
    }
    let st = stats.into_inner().unwrap();
    let mut reasons = std::collections::BTreeMap::new();
    for (_, why) in &st.blocked {
        *reasons.entry(why.as_str()).or_insert(0) += 1;
    }
    for (why, n) in &reasons {
        println!("  {n} mesh shaders need per-pair conversion: {why}");
    }
    for (id, e) in &st.failed {
        println!("FAIL {id}: {}", e.lines().next().unwrap_or(""));
    }
    println!("precache: {} VS mode, {} per-pair, {} lowered 16-bit, {} failed, {:.1} s",
             st.vs_mode, st.blocked.len(), st.lowered, st.failed.len(), t0.elapsed().as_secs_f64());
    // A failed shader may succeed with a later converter, which changes the stamp anyway.
    fs::write(&stamp_path, stamp).map_err(|e| e.to_string())?;
    Ok(())
}

/// `extract <game dir> <out dir> [id...]`: writes the pak's containers (all, or the given ids) as <id>.dxil.
fn extract_main(game: &Path, out: &Path, ids: &[&str]) -> Result<(), String> {
    let root = pak::find_game_root(game).ok_or_else(|| format!("no {} above {}", pak::PAK, game.display()))?;
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut n = 0;
    for c in pak::shaders(&root)? {
        let id = pak::shader_id(&c);
        if ids.is_empty() || ids.contains(&id.as_str()) {
            fs::write(out.join(format!("{id}.dxil")), &c).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    println!("{n} containers written");
    Ok(())
}

fn main() {
    // meshemu\wave-reads-all.txt (next to tools\) turns on MESHEMU_WAVE_READS=all (ir::vs_mode_blocker).
    if exe_dir().join("..").join("wave-reads-all.txt").exists() {
        std::env::set_var("MESHEMU_WAVE_READS", "all");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: meshemu-conv [convert] <dump> <cache> | --lower16 <in> <out> | --opt <in> <out> | \
                 precache <game dir> <out dir> [--lower16] [--jobs N] | corner <dump> <cache> [--out <dir>] [--jobs N] [--limit N] | \
                 all <dump> <new cache> [--jobs N] [--limit N] | \
                 lite <dump> <cache> [--set <name>] [--lite <slice,share,depth,ps>] [--out <dir>] [--jobs N] [--limit N]";
    let r = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--opt", src, dst] => {
            let name = Path::new(src).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
            let r = Dxc::load(&exe_dir()).map_err(ConvertError)
                .and_then(|dxc| guarded(|| opt(&dxc, &read(Path::new(src))?, Path::new(dst))));
            match r {
                Ok(()) => {
                    println!("optimized {name}");
                    Ok(())
                }
                Err(e) => {
                    println!("FAIL opt {name}: {e}");
                    std::process::exit(1);
                }
            }
        }
        ["--lower16", src, dst] => {
            let name = Path::new(src).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
            let r = Dxc::load(&exe_dir()).map_err(ConvertError)
                .and_then(|dxc| guarded(|| lower16(&dxc, &read(Path::new(src))?, Path::new(dst))));
            match r {
                Ok(()) => {
                    println!("lowered {name}");
                    Ok(())
                }
                Err(e) => {
                    println!("FAIL lower16 {name}: {e}");
                    std::process::exit(1);
                }
            }
        }
        ["precache", game, out, rest @ ..] => {
            let mut lower16 = false;
            let mut jobs = std::thread::available_parallelism().map_or(4, |n| n.get());
            let mut it = rest.iter();
            let mut bad = false;
            while let Some(a) = it.next() {
                match *a {
                    "--lower16" => lower16 = true,
                    "--jobs" => match it.next().and_then(|n| n.parse().ok()) {
                        Some(n) => jobs = n,
                        None => bad = true,
                    },
                    _ => bad = true,
                }
            }
            if bad { Err(usage.to_string()) } else { precache_main(Path::new(game), Path::new(out), lower16, jobs) }
        }
        ["extract", game, out, ids @ ..] => extract_main(Path::new(game), Path::new(out), ids),
        // Diagnostics: container -> LLVM text, and LLVM text -> validated container.
        ["disasm", src, dst] => Dxc::load(&exe_dir())
            .and_then(|dxc| disassemble(&dxc, &read(Path::new(src)).map_err(|e| e.0)?).map_err(|e| e.0))
            .and_then(|ll| write(Path::new(dst), ll).map_err(|e| e.0)),
        ["asm", src, dst] => Dxc::load(&exe_dir())
            .and_then(|dxc| assemble(&dxc, &String::from_utf8_lossy(&read(Path::new(src)).map_err(|e| e.0)?)).map_err(|e| e.0))
            .and_then(|c| write(Path::new(dst), c).map_err(|e| e.0)),
        ["corner", dump, cache, rest @ ..] => {
            let mut jobs = std::thread::available_parallelism().map_or(4, |n| n.get());
            let (mut limit, mut out, mut bad) = (usize::MAX, PathBuf::from(cache), false);
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                match (*a, it.next()) {
                    ("--jobs", Some(n)) => jobs = n.parse().unwrap_or(jobs),
                    ("--limit", Some(n)) => limit = n.parse().unwrap_or(limit),
                    ("--out", Some(dir)) => out = PathBuf::from(dir),
                    _ => bad = true,
                }
            }
            if bad { Err(usage.to_string()) } else { corner_main(Path::new(dump), Path::new(cache), &out, jobs, limit) }
        }
        ["all", dump, out, rest @ ..] => {
            let mut jobs = std::thread::available_parallelism().map_or(4, |n| n.get());
            let (mut limit, mut bad) = (usize::MAX, false);
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                match (*a, it.next()) {
                    ("--jobs", Some(n)) => jobs = n.parse().unwrap_or(jobs),
                    ("--limit", Some(n)) => limit = n.parse().unwrap_or(limit),
                    _ => bad = true,
                }
            }
            if bad { Err(usage.to_string()) } else { all_main(Path::new(dump), Path::new(out), jobs, limit) }
        }
        ["lite", dump, cache, rest @ ..] => {
            let mut jobs = std::thread::available_parallelism().map_or(4, |n| n.get());
            let (mut limit, mut name, mut list, mut out, mut bad) = (usize::MAX, "lite".to_string(), None, PathBuf::from(cache), false);
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                match (*a, it.next()) {
                    ("--jobs", Some(n)) => jobs = n.parse().unwrap_or(jobs),
                    ("--limit", Some(n)) => limit = n.parse().unwrap_or(limit),
                    ("--set", Some(n)) => name = n.to_string(),
                    ("--lite", Some(l)) => list = Some(*l),
                    ("--out", Some(dir)) => out = PathBuf::from(dir),
                    _ => bad = true,
                }
            }
            if bad { Err(usage.to_string()) } else { lite_main(Path::new(dump), Path::new(cache), &out, &name, list, jobs, limit) }
        }
        ["convert", dump, cache] | [dump, cache] => convert_main(Path::new(dump), Path::new(cache)),
        _ => Err(usage.to_string()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(2);
    }
}
