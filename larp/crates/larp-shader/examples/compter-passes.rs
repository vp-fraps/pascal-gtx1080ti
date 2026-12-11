//! Counts, without the game, what a translator switch changes: every
//! container of a pipeline list's shader store (`created-shaders.bin`, a
//! copy of it: the run only reads) goes through `emit::translate` as the
//! layer runs it on an NVIDIA card (waves of 32), and one line per
//! container is written: its hash (as the log names it), then the BLAKE3 of
//! the translated DXIL, its length, its stage and the digest in its header
//! (the name meshemu dumps it under), or the error.
//!
//! Run it once per setting (`LARP_SHADER_DIAMONDS=1` or not, with the launcher's
//! `LARP_RT_MISS=1`) and compare the lists: a container whose line differs
//! is a program whose pipelines the driver compiles again. `--validate` also
//! passes each translation through `dxil.dll`'s validator (`LARP_DXIL`, else
//! the newest Windows SDK's); `--only FILE` keeps the containers whose
//! hashes FILE lists, one a line; `--dump DIR` writes each translation there
//! as `<digest>.dxil`.
//!
//! cargo run --release -p larp-shader --example compter-passes -- STORE OUT [--jobs N] [--validate] [--only FILE] [--dump DIR]

use std::collections::HashSet;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use larp_shader::emit::{self, validator::Validator};

const TAG: &[u8; 8] = b"VICPSHD1";

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(store), Some(out)) = (args.next(), args.next()) else {
        eprintln!("compter-passes STORE OUT [--jobs N] [--validate] [--only FILE]");
        std::process::exit(2);
    };
    let (mut jobs, mut validate, mut only) = (4usize, false, None::<HashSet<String>>);
    let mut dump = None::<String>;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--dump" => dump = Some(args.next().expect("--dump DIR")),
            "--jobs" => jobs = args.next().and_then(|n| n.parse().ok()).unwrap_or(4).max(1),
            "--validate" => validate = true,
            "--only" => {
                let text = std::fs::read_to_string(args.next().expect("--only FILE")).expect("--only: read");
                only = Some(text.lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect());
            }
            other => panic!("unknown argument {other}"),
        }
    }
    // As the layer sets them on an NVIDIA card (its log: "wave lanes min=32
    // max=32", "host view heaps: hold 1000000 views"): `larp-gpu`'s
    // `descriptor::host::probe_view_limit` and `title_end`.
    emit::set_host_max_wave(32);
    emit::set_host_nvidia(true);
    emit::set_view_heap_limit(1_000_000 - 1);
    emit::set_view_title_limit(1_000_000 - 2 - (1 << 17) - (1 << 18));
    let dll = validate.then(Validator::default_path).flatten();
    if validate {
        Validator::load(dll.as_deref()).expect("dxil.dll validator");
    }

    let bytes = std::fs::read(&store).expect("read the store");
    assert!(bytes.starts_with(TAG), "not a shader store (created-shaders.bin)");
    let mut containers: Vec<(String, &[u8])> = Vec::new();
    let mut seen = HashSet::new();
    let mut at = TAG.len();
    while at + 4 <= bytes.len() {
        let len = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let Some(c) = bytes.get(at + 4..at + 4 + len) else { break };
        at += 4 + len;
        let hash = blake3::hash(c).to_hex()[..16].to_owned();
        if only.as_ref().is_some_and(|o| !o.contains(&hash)) || !seen.insert(hash.clone()) {
            continue;
        }
        containers.push((hash, c));
    }
    eprintln!("{} containers, passes {:#x}", containers.len(), emit::shader_opt());

    let began = std::time::Instant::now();
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(Vec::with_capacity(containers.len()));
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                let mut validator = validate.then(|| Validator::load(dll.as_deref()).expect("validator"));
                let mut mine = Vec::new();
                while let Some((hash, c)) = containers.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let line = match emit::translate(c) {
                        Ok(mut shader) => {
                            let digest = blake3::hash(&shader.dxil).to_hex()[..16].to_owned();
                            // The name meshemu's dump gives it: the container's digest.
                            let named: String =
                                shader.dxil.get(4..20).unwrap_or_default().iter().map(|b| format!("{b:02x}")).collect();
                            if let Some(dir) = &dump {
                                let _ = std::fs::write(format!("{dir}/{named}.dxil"), &shader.dxil);
                            }
                            let mut line = format!("{hash} {digest} {} {:?} {named}", shader.dxil.len(), shader.stage);
                            if let Some(v) = validator.as_mut() {
                                match v.validate(&mut shader.dxil) {
                                    Ok(()) => line.push_str(" valide"),
                                    Err(text) => {
                                        let first = text.lines().find(|l| l.contains("error")).unwrap_or("?");
                                        line.push_str(&format!(" invalide {}", first.trim()));
                                    }
                                }
                            }
                            line
                        }
                        Err(e) => format!("{hash} erreur {e}"),
                    };
                    mine.push(line);
                }
                lines.lock().unwrap().extend(mine);
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    let mut file = std::io::BufWriter::new(std::fs::File::create(&out).expect("create OUT"));
    for l in &lines {
        writeln!(file, "{l}").unwrap();
    }
    eprintln!("{} lines in {:.1} s", lines.len(), began.elapsed().as_secs_f64());
}
