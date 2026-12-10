//! The corner conversion made lighter ("lite"), and the check that a lighter one gives what the plain one gives.
//!
//! The plain corner vertex shader (ir::convert_ms_to_corner_vs) holds the mesh shader's body twice, whole:
//! once as the primitive's thread, for the corner's vertex index, and once as that vertex's thread, for its
//! outputs. What each copy does not need is left for the driver to find. Here it is taken out beforehand:
//!
//! * slice: each copy keeps only what its own result depends on (the first: EmitIndices and
//!   SetMeshOutputCounts; the second: the vertex outputs), branches included. Dead code elimination with
//!   control dependence, as in Cytron et al., "Efficiently Computing Static Single Assignment Form and the
//!   Control Dependence Graph", section 7.1.
//! * share: what the first copy has already computed and no thread computes differently (the meshlet's
//!   header: handles, loads, integer math) is not computed again by the second. Only values that cannot
//!   round: every floating-point operation of the second copy stays in it, in its order.
//! * depth / ps: vertex outputs that nothing reads (no pixel shader: all but the position and the clip and
//!   cull distances; with one: the components it never loads) are stored as zero, and the slice then drops
//!   what computed them.
//!
//! None of these changes a value that is read. `check` runs both vertex shaders, the plain one and the lighter
//! one, on the same made-up resource contents for a sample of corners and compares every output bit for bit;
//! a conversion that differs is refused, and the plain one stays in use for that pair.

use crate::ir::{ConvertError, R};
use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

macro_rules! bail {
    ($($t:tt)*) => { return Err(ConvertError(format!($($t)*))) };
}

macro_rules! re {
    ($s:expr) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
        &*RE
    }};
}

/// The revision of the lighter conversions: sets of another revision are made again.
pub const LITE_REV: u32 = 1;

/// Which of the lightenings a set is made with (MESHEMU_LITE, a comma-separated list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lite {
    pub slice: bool,
    pub share: bool,
    pub depth: bool,
    pub ps: bool,
}

impl Lite {
    /// What a set is made with when nothing says otherwise: everything whose result does not depend on the
    /// pixel shader of a pair that has one.
    pub const DEFAULT: Lite = Lite { slice: true, share: true, depth: true, ps: false };

    pub fn parse(list: &str) -> Result<Lite, String> {
        let mut l = Lite { slice: false, share: false, depth: false, ps: false };
        for w in list.split([',', ' ', '+']).map(str::trim).filter(|w| !w.is_empty()) {
            match w {
                "slice" => l.slice = true,
                "share" => l.share = true,
                "depth" => l.depth = true,
                "ps" => l.ps = true,
                "default" => l = Lite::DEFAULT,
                "all" => l = Lite { slice: true, share: true, depth: true, ps: true },
                "none" => {}
                _ => return Err(format!("unknown lightening '{w}' (slice, share, depth, ps, default, all, none)")),
            }
        }
        Ok(l)
    }

    /// The list `parse` reads back, in a fixed order ("none" when empty).
    pub fn list(&self) -> String {
        let on: Vec<&str> = [("slice", self.slice), ("share", self.share), ("depth", self.depth), ("ps", self.ps)]
            .iter().filter(|(_, b)| *b).map(|(n, _)| *n).collect();
        if on.is_empty() { "none".into() } else { on.join(",") }
    }
}

// ------------------------------------------------------------------------------------------------
// The body of a function as blocks of instructions
// ------------------------------------------------------------------------------------------------

#[derive(Clone)]
enum Term {
    Ret,
    Br(String),
    Cond(String, String),
}

#[derive(Clone)]
struct Inst {
    /// The line as it is written out.
    text: String,
    /// The line without its comment.
    code: String,
    def: Option<String>,
    /// The values of this function the instruction reads (names without '%').
    uses: Vec<String>,
    /// A phi's predecessor labels.
    phi: Vec<String>,
    term: Option<Term>,
}

struct Block {
    label: String,
    head: String,
    insts: Vec<Inst>,
}

struct Func {
    blocks: Vec<Block>,
    index: HashMap<String, usize>,
    /// Where each value is defined: (block, instruction).
    defs: HashMap<String, (usize, usize)>,
    succ: Vec<Vec<usize>>,
    pred: Vec<Vec<usize>>,
}

fn label_name(ln: &str) -> Option<String> {
    re!(r"^; <label>:(\d+)").captures(ln).map(|c| c[1].to_string())
        .or_else(|| re!(r"^([\w.$-]+):").captures(ln).map(|c| c[1].to_string()))
}

fn code_of(ln: &str) -> &str {
    ln.split(';').next().unwrap_or("").trim_end()
}

fn value_tokens<'a>(code: &'a str) -> impl Iterator<Item = &'a str> {
    re!(r"%([\w.$-]+)").captures_iter(code).map(|c| c.get(1).unwrap().as_str())
}

impl Func {
    /// `body`: the lines of a function between its braces; the first one is a label.
    fn parse(body: &[String]) -> R<Func> {
        let mut blocks: Vec<Block> = vec![];
        for ln in body {
            if let Some(l) = label_name(ln) {
                blocks.push(Block { label: l, head: ln.clone(), insts: vec![] });
                continue;
            }
            let code = code_of(ln);
            let t = code.trim();
            if t.is_empty() {
                continue;
            }
            let Some(b) = blocks.last_mut() else { bail!("an instruction before the first label") };
            if b.insts.last().is_some_and(|i| i.term.is_some()) {
                bail!("an instruction after a block's end: {t}");
            }
            let term = if t == "ret void" {
                Some(Term::Ret)
            } else if let Some(c) = re!(r"^br label %([\w.$-]+)$").captures(t) {
                Some(Term::Br(c[1].to_string()))
            } else if let Some(c) = re!(r"^br i1 \S+, label %([\w.$-]+), label %([\w.$-]+)$").captures(t) {
                Some(Term::Cond(c[1].to_string(), c[2].to_string()))
            } else if re!(r"^(br|ret|switch|unreachable|indirectbr|invoke|resume)\b").is_match(t) {
                bail!("a block end the lighter conversion does not handle: {t}");
            } else {
                None
            };
            let def = re!(r"^\s*%([\w.$-]+) = ").captures(code).map(|c| c[1].to_string());
            let phi = if def.is_some() && re!(r"= phi ").is_match(code) {
                re!(r"\[\s*[^,\]]+,\s*%([\w.$-]+)\s*\]").captures_iter(code).map(|c| c[1].to_string()).collect()
            } else {
                vec![]
            };
            b.insts.push(Inst { text: ln.clone(), code: code.to_string(), def, uses: vec![], phi, term });
        }
        let mut index = HashMap::new();
        let mut defs = HashMap::new();
        for (bi, b) in blocks.iter().enumerate() {
            if index.insert(b.label.clone(), bi).is_some() {
                bail!("label {} twice", b.label);
            }
            if !b.insts.last().is_some_and(|i| i.term.is_some()) {
                bail!("block {} has no end", b.label);
            }
            for (ii, i) in b.insts.iter().enumerate() {
                if let Some(d) = &i.def {
                    if defs.insert(d.clone(), (bi, ii)).is_some() {
                        bail!("value %{d} defined twice");
                    }
                }
            }
        }
        if blocks.is_empty() {
            bail!("an empty function");
        }
        let n = blocks.len();
        let (mut succ, mut pred) = (vec![vec![]; n], vec![vec![]; n]);
        for (bi, b) in blocks.iter().enumerate() {
            let names: Vec<&String> = match b.insts.last().unwrap().term.as_ref().unwrap() {
                Term::Ret => vec![],
                Term::Br(a) => vec![a],
                Term::Cond(a, c) => vec![a, c],
            };
            for name in names {
                let Some(&s) = index.get(name) else { bail!("branch to an unknown label %{name}") };
                if !succ[bi].contains(&s) {
                    succ[bi].push(s);
                    pred[s].push(bi);
                }
            }
        }
        let mut f = Func { blocks, index, defs, succ, pred };
        f.read_uses();
        Ok(f)
    }

    fn read_uses(&mut self) {
        let defs = &self.defs;
        for b in &mut self.blocks {
            for i in &mut b.insts {
                let rhs = match &i.def {
                    Some(_) => i.code.split_once(" = ").map_or("", |p| p.1),
                    None => i.code.as_str(),
                };
                let mut uses: Vec<String> = vec![];
                for t in value_tokens(rhs) {
                    if defs.contains_key(t) && !uses.iter().any(|u| u == t) {
                        uses.push(t.to_string());
                    }
                }
                i.uses = uses;
            }
        }
    }

    fn rets(&self) -> Vec<usize> {
        (0..self.blocks.len()).filter(|&b| matches!(self.blocks[b].insts.last().unwrap().term, Some(Term::Ret))).collect()
    }
}

const NONE: usize = usize::MAX;

/// Immediate dominators of a graph from `root` (Cooper, Harvey, Kennedy: "A Simple, Fast Dominance
/// Algorithm"); NONE for a node `root` does not reach.
fn idoms(n: usize, root: usize, succ: &[Vec<usize>], pred: &[Vec<usize>]) -> Vec<usize> {
    let mut post = vec![];
    let mut seen = vec![false; n];
    let mut stack = vec![(root, 0usize)];
    seen[root] = true;
    while let Some((b, i)) = stack.pop() {
        if i < succ[b].len() {
            stack.push((b, i + 1));
            let s = succ[b][i];
            if !seen[s] {
                seen[s] = true;
                stack.push((s, 0));
            }
        } else {
            post.push(b);
        }
    }
    let rpo: Vec<usize> = post.iter().rev().copied().collect();
    let mut order = vec![NONE; n];
    for (k, &b) in rpo.iter().enumerate() {
        order[b] = k;
    }
    let mut idom = vec![NONE; n];
    idom[root] = root;
    let intersect = |idom: &[usize], mut a: usize, mut b: usize| {
        while a != b {
            while order[a] > order[b] {
                a = idom[a];
            }
            while order[b] > order[a] {
                b = idom[b];
            }
        }
        a
    };
    let mut changed = true;
    while changed {
        changed = false;
        for &b in rpo.iter().skip(1) {
            let mut new = NONE;
            for &p in &pred[b] {
                if idom[p] != NONE {
                    new = if new == NONE { p } else { intersect(&idom, p, new) };
                }
            }
            if new != NONE && idom[b] != new {
                idom[b] = new;
                changed = true;
            }
        }
    }
    idom
}

/// What the passes below ask of the control flow graph.
struct Flow {
    /// Immediate dominators.
    idom: Vec<usize>,
    /// Immediate post-dominators; `exit` (the number of blocks) is the one node every return leads to.
    ipdom: Vec<usize>,
    exit: usize,
    /// The blocks whose branch decides whether a block runs (its control dependence).
    cd: Vec<Vec<usize>>,
    /// Blocks on a cycle.
    cyclic: Vec<bool>,
    /// Blocks every run of the function passes exactly once.
    once: Vec<bool>,
}

impl Flow {
    fn of(f: &Func) -> R<Flow> {
        let n = f.blocks.len();
        let idom = idoms(n, 0, &f.succ, &f.pred);
        if let Some(b) = (0..n).find(|&b| idom[b] == NONE) {
            bail!("block {} is never reached", f.blocks[b].label);
        }
        if !f.pred[0].is_empty() {
            bail!("a branch back to the entry block");
        }
        // The same on the reversed graph, from one exit node after every return.
        let exit = n;
        let rets = f.rets();
        if rets.is_empty() {
            bail!("no return");
        }
        let mut rsucc: Vec<Vec<usize>> = f.pred.clone();
        rsucc.push(rets.clone());
        let mut rpred: Vec<Vec<usize>> = f.succ.clone();
        rpred.push(vec![]);
        for &r in &rets {
            rpred[r].push(exit);
        }
        let ipdom = idoms(n + 1, exit, &rsucc, &rpred);
        if let Some(b) = (0..n).find(|&b| ipdom[b] == NONE) {
            bail!("block {} never reaches a return", f.blocks[b].label);
        }
        let mut cd = vec![vec![]; n];
        for c in 0..n {
            for &s in &f.succ[c] {
                let mut runner = s;
                while runner != ipdom[c] {
                    if runner == exit {
                        bail!("control dependence of block {} runs past the exit", f.blocks[c].label);
                    }
                    if !cd[runner].contains(&c) {
                        cd[runner].push(c);
                    }
                    runner = ipdom[runner];
                }
            }
        }
        let mut cyclic = vec![false; n];
        for b in 0..n {
            let mut seen = vec![false; n];
            let mut todo = f.succ[b].clone();
            while let Some(x) = todo.pop() {
                if x == b {
                    cyclic[b] = true;
                    break;
                }
                if !seen[x] {
                    seen[x] = true;
                    todo.extend(&f.succ[x]);
                }
            }
        }
        // Every run passes a block that dominates every return; once, if it is on no cycle.
        let mut once = vec![true; n];
        for &r in &rets {
            let mut doms = vec![false; n];
            let mut x = r;
            loop {
                doms[x] = true;
                if x == 0 {
                    break;
                }
                x = idom[x];
            }
            for b in 0..n {
                once[b] &= doms[b];
            }
        }
        for b in 0..n {
            once[b] &= !cyclic[b];
        }
        Ok(Flow { idom, ipdom, exit, cd, cyclic, once })
    }
}

// ------------------------------------------------------------------------------------------------
// slice: what a set of instructions depends on, and nothing else
// ------------------------------------------------------------------------------------------------

const LOADS: &str = r"@dx\.op\.(rawBufferLoad|bufferLoad|cbufferLoadLegacy|textureLoad|sample\w*|textureGather\w*)\.";

struct Sliced {
    lines: Vec<String>,
    /// The values the slice computes.
    live: HashSet<String>,
    insts: usize,
    loads: usize,
}

/// The function with only the instructions `root` names, the returns, and what those depend on, through
/// values and through branches. `given`: values that come from elsewhere (not computed here, and nothing
/// kept for them). `whole`: every instruction is kept (only the `given` ones go).
fn slice(f: &Func, flow: &Flow, root: &dyn Fn(&Inst) -> bool, given: &HashSet<String>, whole: bool) -> R<Sliced> {
    let n = f.blocks.len();
    let mut live: Vec<Vec<bool>> = f.blocks.iter().map(|b| vec![false; b.insts.len()]).collect();
    let mut work: Vec<(usize, usize)> = vec![];
    let is_given = |i: &Inst| i.def.as_ref().is_some_and(|d| given.contains(d));
    for (bi, b) in f.blocks.iter().enumerate() {
        for (ii, i) in b.insts.iter().enumerate() {
            let keep = matches!(i.term, Some(Term::Ret)) || root(i) || (whole && (i.def.is_some() || i.term.is_some()));
            if keep && !is_given(i) {
                live[bi][ii] = true;
                work.push((bi, ii));
            }
        }
    }
    let mut block_seen = vec![false; n];
    while let Some((bi, ii)) = work.pop() {
        let mut mark = |b: usize, i: usize, live: &mut Vec<Vec<bool>>| {
            if !live[b][i] && !is_given(&f.blocks[b].insts[i]) {
                live[b][i] = true;
                work.push((b, i));
            }
        };
        let inst = &f.blocks[bi].insts[ii];
        if !block_seen[bi] {
            block_seen[bi] = true;
            for &c in &flow.cd[bi] {
                mark(c, f.blocks[c].insts.len() - 1, &mut live);
            }
        }
        for u in &inst.uses {
            let (db, di) = f.defs[u];
            mark(db, di, &mut live);
        }
        for p in &inst.phi {
            let Some(&pb) = f.index.get(p) else { bail!("phi of an unknown block %{p}") };
            mark(pb, f.blocks[pb].insts.len() - 1, &mut live);
        }
    }

    // A conditional branch nothing kept depends on goes straight to where its two ways meet.
    let mut new_succ: Vec<Vec<usize>> = f.succ.clone();
    let mut new_term: Vec<Option<String>> = vec![None; n];
    for bi in 0..n {
        let last = f.blocks[bi].insts.len() - 1;
        if matches!(f.blocks[bi].insts[last].term, Some(Term::Cond(..))) && !live[bi][last] {
            let to = flow.ipdom[bi];
            if to == flow.exit {
                bail!("a dropped branch of block {} has no meeting point", f.blocks[bi].label);
            }
            new_succ[bi] = vec![to];
            new_term[bi] = Some(format!("  br label %{}", f.blocks[to].label));
        }
    }
    let mut reach = vec![false; n];
    let mut todo = vec![0usize];
    while let Some(b) = todo.pop() {
        if !reach[b] {
            reach[b] = true;
            todo.extend(&new_succ[b]);
        }
    }
    // Every kept phi still has exactly its predecessors.
    for bi in (0..n).filter(|&b| reach[b]) {
        let mut preds: Vec<&str> = (0..n).filter(|&p| reach[p] && new_succ[p].contains(&bi))
            .map(|p| f.blocks[p].label.as_str()).collect();
        preds.sort_unstable();
        for (ii, i) in f.blocks[bi].insts.iter().enumerate() {
            if live[bi][ii] && i.def.is_some() && i.code.contains("= phi ") {
                let mut have: Vec<&str> = i.phi.iter().map(String::as_str).collect();
                have.sort_unstable();
                if have != preds {
                    bail!("phi %{} of block {} would lose a predecessor", i.def.as_deref().unwrap_or(""), f.blocks[bi].label);
                }
            }
        }
    }
    for (bi, b) in f.blocks.iter().enumerate() {
        for (ii, i) in b.insts.iter().enumerate() {
            if live[bi][ii] && !reach[bi] {
                bail!("a kept instruction of block {} would not be reached: {}", b.label, i.code.trim());
            }
        }
    }

    let loads = Regex::new(LOADS).unwrap();
    let mut out = Sliced { lines: vec![], live: HashSet::new(), insts: 0, loads: 0 };
    for bi in (0..n).filter(|&b| reach[b]) {
        let b = &f.blocks[bi];
        out.lines.push(b.head.clone());
        let last = b.insts.len() - 1;
        for (ii, i) in b.insts.iter().enumerate() {
            if ii == last {
                out.lines.push(new_term[bi].clone().unwrap_or_else(|| i.text.clone()));
            } else if live[bi][ii] {
                out.lines.push(i.text.clone());
                out.insts += 1;
                if loads.is_match(&i.code) {
                    out.loads += 1;
                }
                if let Some(d) = &i.def {
                    out.live.insert(d.clone());
                }
            }
        }
        out.lines.push(String::new());
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------------------
// share: values no thread of a group computes differently
// ------------------------------------------------------------------------------------------------

/// The values that may differ from one thread of a group to another: those that depend on the thread id
/// through their operands, a phi whose incoming edge a branch on such a value picks, and (to stay on the
/// safe side of trip counts) everything defined on a cycle.
fn divergent(f: &Func, flow: &Flow) -> HashSet<String> {
    let n = f.blocks.len();
    let tid = re!(r"@dx\.op\.(threadIdInGroup|flattenedThreadIdInGroup|threadId|waveGetLaneIndex)\b");
    let mut div: HashSet<String> = HashSet::new();
    for (bi, b) in f.blocks.iter().enumerate() {
        for i in &b.insts {
            if let Some(d) = &i.def {
                if tid.is_match(&i.code) || flow.cyclic[bi] {
                    div.insert(d.clone());
                }
            }
        }
    }
    // The condition of each block's conditional branch.
    let cond: Vec<Option<String>> = f.blocks.iter().map(|b| {
        let t = b.insts.last().unwrap();
        match t.term {
            Some(Term::Cond(..)) => Some(t.uses.first().cloned().unwrap_or_default()),
            _ => None,
        }
    }).collect();
    // The blocks on paths from d to p, p left out.
    let region = |d: usize, p: usize| -> Vec<usize> {
        let mut fwd = vec![false; n];
        let mut todo = vec![d];
        while let Some(x) = todo.pop() {
            if x != p && !fwd[x] {
                fwd[x] = true;
                todo.extend(&f.succ[x]);
            }
        }
        let mut bwd = vec![false; n];
        let mut todo = f.pred[p].clone();
        while let Some(x) = todo.pop() {
            if !bwd[x] {
                bwd[x] = true;
                if x != d {
                    todo.extend(&f.pred[x]);
                }
            }
        }
        (0..n).filter(|&x| fwd[x] && bwd[x]).collect()
    };
    let mut control: HashMap<usize, Vec<String>> = HashMap::new();
    let mut changed = true;
    while changed {
        changed = false;
        for (bi, b) in f.blocks.iter().enumerate() {
            for i in &b.insts {
                let Some(d) = &i.def else { continue };
                if div.contains(d) {
                    continue;
                }
                let mut is = i.uses.iter().any(|u| div.contains(u));
                if !is && !i.phi.is_empty() {
                    let conds = control.entry(bi).or_insert_with(|| {
                        let d = flow.idom[bi];
                        if d == bi { vec![] } else { region(d, bi).into_iter().filter_map(|x| cond[x].clone()).collect() }
                    });
                    // A branch on a constant has no name: it picks the same edge for every thread.
                    is = conds.iter().any(|c| div.contains(c));
                }
                if is {
                    div.insert(d.clone());
                    changed = true;
                }
            }
        }
    }
    div
}

/// Handles of resources something may write (unordered access): a read of one is not taken from the
/// other copy.
fn written_handles(f: &Func) -> HashSet<String> {
    let mut w: HashSet<String> = HashSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for b in &f.blocks {
            for i in &b.insts {
                let Some(d) = &i.def else { continue };
                if w.contains(d) {
                    continue;
                }
                let uav_bind = i.code.contains("@dx.op.createHandleFromBinding(") && re!(r"i8 1 \}").is_match(&i.code);
                let uav_props = re!(r"@dx\.op\.annotateHandle\(.*%dx\.types\.ResourceProperties \{ i32 (\d+),")
                    .captures(&i.code).is_some_and(|c| c[1].parse::<u64>().is_ok_and(|p| p & 0x1000 != 0));
                let through = i.code.contains("@dx.op.annotateHandle(") && i.uses.iter().any(|u| w.contains(u));
                // Anything but a plain binding, a heap entry or an annotation that yields a handle is unknown.
                let unknown = i.code.contains("call %dx.types.Handle ")
                    && !re!(r"@dx\.op\.(createHandleFromBinding|createHandleFromHeap|annotateHandle)\(").is_match(&i.code);
                if uav_bind || uav_props || through || unknown {
                    w.insert(d.clone());
                    changed = true;
                }
            }
        }
    }
    w
}

/// Whether the second copy may take this instruction's value from the first: nothing that rounds, nothing
/// that reads what may be written.
fn shareable(i: &Inst, written: &HashSet<String>) -> bool {
    let Some(rhs) = i.code.split_once(" = ").map(|p| p.1.trim_start()) else { return false };
    if i.uses.iter().any(|u| written.contains(u)) {
        return false;
    }
    let op = rhs.split_whitespace().next().unwrap_or("");
    match op {
        "add" | "sub" | "mul" | "udiv" | "sdiv" | "urem" | "srem" | "shl" | "lshr" | "ashr" | "and" | "or" | "xor"
        | "icmp" | "select" | "zext" | "sext" | "trunc" | "bitcast" | "extractvalue" | "phi" | "getelementptr" | "load" => true,
        "call" => re!(r"@dx\.op\.(createHandleFromBinding|createHandleFromHeap|annotateHandle|cbufferLoadLegacy\.\w+|rawBufferLoad\.\w+|bufferLoad\.\w+|textureLoad\.\w+|getDimensions|binary\.i32|unary\.i32|unaryBits\.i32|tertiary\.i32|waveReadLaneFirst\.i32|groupId\.i32)\(")
            .is_match(rhs),
        _ => false,
    }
}

// ------------------------------------------------------------------------------------------------
// The plan of a lighter corner vertex shader
// ------------------------------------------------------------------------------------------------

/// Counts of one conversion, for the log.
#[derive(Clone, Copy, Default, Debug)]
pub struct Counts {
    /// The mesh shader's body: instructions (block ends left out) and loads.
    pub body: (usize, usize),
    /// The first copy (the primitive's thread) and the second (the vertex's), as written.
    pub first: (usize, usize),
    pub second: (usize, usize),
    /// Of the second copy's, taken from the first.
    pub shared: (usize, usize),
    /// Vertex output components stored as zero.
    pub zeroed: usize,
}

pub struct Plan {
    /// The body for the first copy and for the second.
    pub first: Vec<String>,
    pub second: Vec<String>,
    /// Values the second copy takes from the first.
    pub shared: HashSet<String>,
    pub counts: Counts,
}

const STORE: &str = r"^(\s*call void @dx\.op\.storeVertexOutput\.\w+\(i32 171, i32 (\d+), i32 [^,]+, i8 (\d+), )(\w+) ([^,]+)(, i32 [^)]+\).*)$";

/// `body`: the mesh shader's entry function between its braces, a label first. `keep`: the vertex output
/// components (signature element, column) something reads; the others are stored as zero. None: all.
pub fn plan(body: &[String], lite: &Lite, keep: Option<&HashSet<(i64, i64)>>) -> R<Plan> {
    let mut f = Func::parse(body)?;
    let store = Regex::new(STORE).unwrap();
    let mut counts = Counts::default();
    let loads = Regex::new(LOADS).unwrap();
    for b in &mut f.blocks {
        for i in &mut b.insts {
            if i.term.is_none() {
                counts.body.0 += 1;
                if loads.is_match(&i.code) {
                    counts.body.1 += 1;
                }
            }
            if i.term.is_some() {
                continue;
            }
            if i.def.is_some() {
                // A value whose instruction also acts (a write through an unordered-access view, a function
                // of the shader's own) must not be dropped with its value, nor run once for two threads.
                if re!(r" = (?:tail )?call ").is_match(&i.code)
                    && (!i.code.contains(" @dx.op.") || re!(r"@dx\.op\.(atomic\w*|\w*[Ss]tore\w*|writeSamplerFeedback\w*)\.").is_match(&i.code))
                {
                    bail!("a call with an effect the lighter conversion does not know: {}", i.code.trim());
                }
                continue;
            }
            // Nothing else may act on its own: the copies drop what they do not name.
            if !re!(r"^\s*call void @dx\.op\.(setMeshOutputCounts|emitIndices|storeVertexOutput\.\w+)\(").is_match(&i.code) {
                bail!("an instruction with an effect the lighter conversion does not know: {}", i.code.trim());
            }
            let Some(keep) = keep else { continue };
            if !i.code.contains("@dx.op.storeVertexOutput.") {
                continue;
            }
            let Some(c) = store.captures(&i.text) else { bail!("a vertex output store of an unknown form: {}", i.code.trim()) };
            let (sig, col): (i64, i64) = (c[2].parse().unwrap(), c[3].parse().unwrap());
            if keep.contains(&(sig, col)) {
                continue;
            }
            let zero = match &c[4] {
                "float" => "0.000000e+00",
                "i32" | "i16" => "0",
                "half" => "0xH0000",
                other => bail!("a vertex output of type {other}"),
            };
            let text = format!("{}{} {}{}", &c[1], &c[4], zero, &c[6]);
            i.code = code_of(&text).to_string();
            i.text = text;
            counts.zeroed += 1;
        }
    }
    f.read_uses();
    let flow = Flow::of(&f)?;
    let none = HashSet::new();
    let first_root = |i: &Inst| i.def.is_none() && re!(r"@dx\.op\.(setMeshOutputCounts|emitIndices)\(").is_match(&i.code);
    let second_root = |i: &Inst| i.def.is_none() && i.code.contains("@dx.op.storeVertexOutput.");
    // Without slice, a copy keeps every instruction that has a value (and its own effects, as before).
    let first = slice(&f, &flow, &first_root, &none, !lite.slice)?;
    let alone = slice(&f, &flow, &second_root, &none, !lite.slice)?;
    let mut shared: HashSet<String> = HashSet::new();
    if lite.share {
        let div = divergent(&f, &flow);
        let written = written_handles(&f);
        for (bi, b) in f.blocks.iter().enumerate() {
            if !flow.once[bi] {
                continue;
            }
            for i in &b.insts {
                let Some(d) = &i.def else { continue };
                if first.live.contains(d) && alone.live.contains(d) && !div.contains(d) && shareable(i, &written) {
                    shared.insert(d.clone());
                }
            }
        }
    }
    let second = if shared.is_empty() { alone } else { slice(&f, &flow, &second_root, &shared, !lite.slice)? };
    counts.first = (first.insts, first.loads);
    counts.second = (second.insts, second.loads);
    for d in &shared {
        let (bi, ii) = f.defs[d];
        counts.shared.0 += 1;
        if loads.is_match(&f.blocks[bi].insts[ii].code) {
            counts.shared.1 += 1;
        }
    }
    Ok(Plan { first: first.lines, second: second.lines, shared, counts })
}

// ------------------------------------------------------------------------------------------------
// check: two vertex shaders run on the same made-up data
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Rv {
    S(usize),
    C(u64),
}

#[derive(Clone, Copy)]
enum IntOp { Add, Sub, Mul, UDiv, SDiv, URem, SRem, Shl, LShr, AShr, And, Or, Xor }

#[derive(Clone, Copy)]
enum Cast { ZExt, SExt, Trunc, Bits, UiToFp, SiToFp, FpToUi, FpToSi }

#[derive(Clone, Copy)]
enum Exact { UMin, UMax, IMin, IMax, CountBits, Bfrev, FirstLo, FirstHi, IMad }

enum Op {
    Int(IntOp, u32, Rv, Rv),
    ICmp(u8, u32, Rv, Rv),
    Select(Rv, Rv, Rv),
    Cast(Cast, u32, u32, Rv),
    Extract(Rv, usize),
    Alloca,
    Load(usize),
    Store(Rv, usize),
    Input(Rv),
    Output(Rv, Rv, Rv, Rv),
    /// A handle: a number made of what names the resource.
    Handle(u64, Vec<Rv>),
    /// A load: words of made-up data at (handle, address); the step from one component to the next.
    Data(Rv, Vec<Rv>, u64),
    Exact(Exact, Vec<Rv>),
    /// Anything else, and every floating-point operation: a fixed function of the instruction's form and of
    /// its operands, in their order. Two shaders then agree only if each such value is computed by the same
    /// operations on the same values: a multiply-add taken apart, or two terms swapped, is a difference.
    Other(u64, Vec<Rv>),
}

enum PTerm {
    Ret,
    Br(usize),
    Cond(Rv, usize, usize),
}

struct PBlock {
    phis: Vec<(usize, Vec<(usize, Rv)>)>,
    ops: Vec<(usize, Op)>,
    term: PTerm,
}

/// A vertex shader's entry function, ready to run.
pub struct Prog {
    blocks: Vec<PBlock>,
    slots: usize,
}

fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn hash_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

fn bits_of(ty: &str) -> Option<u32> {
    match ty {
        "i1" => Some(1),
        "i8" => Some(8),
        "i16" => Some(16),
        "i32" => Some(32),
        "i64" => Some(64),
        _ => None,
    }
}

fn mask_to(v: u64, bits: u32) -> u64 {
    if bits >= 64 { v } else { v & ((1u64 << bits) - 1) }
}

fn sext(v: u64, bits: u32) -> i64 {
    if bits >= 64 { v as i64 } else { ((v << (64 - bits)) as i64) >> (64 - bits) }
}

fn f(v: u64) -> f32 {
    f32::from_bits(v as u32)
}

fn fb(x: f32) -> u64 {
    x.to_bits() as u64
}

/// The top-level arguments of a call's parentheses.
fn split_args(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (vec![], 0i32, 0usize);
    for (k, ch) in s.char_indices() {
        match ch {
            '{' | '[' | '(' | '<' => depth += 1,
            '}' | ']' | ')' | '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..k].trim());
                start = k + 1;
            }
            _ => {}
        }
    }
    if !s[start..].trim().is_empty() {
        out.push(s[start..].trim());
    }
    out
}

impl Prog {
    /// `lines`: a function from the line after `define` to the one before its closing brace. The first
    /// block may have no label.
    pub fn compile(lines: &[String]) -> R<Prog> {
        // Blocks and the slot of every value.
        let mut raw: Vec<(String, Vec<&str>)> = vec![(String::new(), vec![])];
        for ln in lines {
            if let Some(l) = label_name(ln) {
                if raw.len() == 1 && raw[0].1.is_empty() && raw[0].0.is_empty() {
                    raw[0].0 = l;
                } else {
                    raw.push((l, vec![]));
                }
                continue;
            }
            let code = code_of(ln);
            if !code.trim().is_empty() {
                raw.last_mut().unwrap().1.push(code);
            }
        }
        let index: HashMap<&str, usize> = raw.iter().enumerate().map(|(k, b)| (b.0.as_str(), k)).collect();
        let mut slot: HashMap<&str, usize> = HashMap::new();
        for (_, codes) in &raw {
            for code in codes {
                if let Some(c) = re!(r"^\s*%([\w.$-]+) = ").captures(code) {
                    let n = slot.len();
                    if slot.insert(c.get(1).unwrap().as_str(), n).is_some() {
                        bail!("check: value %{} defined twice", &c[1]);
                    }
                }
            }
        }
        let rv = |tok: &str| -> Rv {
            let t = tok.trim();
            if let Some(name) = t.strip_prefix('%') {
                if let Some(&s) = slot.get(name) {
                    return Rv::S(s);
                }
            }
            Rv::C(constant(t))
        };
        // The value of a typed operand ("i32 %5", "float 1.0", a constant aggregate).
        let arg = |a: &str| -> Rv {
            if a.contains('{') {
                return Rv::C(hash_str(a));
            }
            rv(a.rsplit(' ').next().unwrap_or(a))
        };
        let block = |name: &str| -> R<usize> {
            index.get(name).copied().ok_or_else(|| ConvertError(format!("check: branch to an unknown label %{name}")))
        };
        let mut blocks = vec![];
        for (_, codes) in &raw {
            let mut pb = PBlock { phis: vec![], ops: vec![], term: PTerm::Ret };
            let mut ended = false;
            for code in codes {
                let t = code.trim();
                if ended {
                    bail!("check: an instruction after a block's end: {t}");
                }
                if t == "ret void" {
                    ended = true;
                    continue;
                }
                if let Some(c) = re!(r"^br label %([\w.$-]+)$").captures(t) {
                    pb.term = PTerm::Br(block(&c[1])?);
                    ended = true;
                    continue;
                }
                if let Some(c) = re!(r"^br i1 (\S+), label %([\w.$-]+), label %([\w.$-]+)$").captures(t) {
                    pb.term = PTerm::Cond(rv(&c[1]), block(&c[2])?, block(&c[3])?);
                    ended = true;
                    continue;
                }
                if re!(r"^(br|ret|switch|unreachable|indirectbr|invoke|resume)\b").is_match(t) {
                    bail!("check: a block end it does not run: {t}");
                }
                let (dst, rhs) = match re!(r"^%([\w.$-]+) = (.*)$").captures(t) {
                    Some(c) => (slot[c.get(1).unwrap().as_str()], c.get(2).unwrap().as_str()),
                    None => (NONE, t),
                };
                if let Some(rest) = rhs.strip_prefix("phi ") {
                    let mut inc = vec![];
                    for c in re!(r"\[\s*([^,\]]+),\s*%([\w.$-]+)\s*\]").captures_iter(rest) {
                        inc.push((block(&c[2])?, rv(&c[1])));
                    }
                    pb.phis.push((dst, inc));
                    continue;
                }
                pb.ops.push((dst, compile_op(rhs, dst != NONE, &rv, &arg, &slot)?));
            }
            if !ended {
                bail!("check: a block without an end");
            }
            blocks.push(pb);
        }
        Ok(Prog { blocks, slots: slot.len() })
    }

    /// The outputs of one vertex: (signature element, row, column) -> the bits stored last; and what it ran:
    /// instructions, and loads of resource data among them.
    pub fn run(&self, vertex: u32, instance: u32, seed: u64, byte_mask: u8) -> R<(BTreeMap<(u64, u64, u64), u64>, [usize; 2])> {
        let mut v: Vec<[u64; 5]> = vec![[0; 5]; self.slots];
        let mut out = BTreeMap::new();
        let mut loads = 0usize;
        let data_mask = (byte_mask as u64) * 0x0101_0101;
        let get = |v: &Vec<[u64; 5]>, r: Rv| -> u64 {
            match r {
                Rv::S(s) => v[s][0],
                Rv::C(c) => c,
            }
        };
        let (mut cur, mut from, mut steps) = (0usize, NONE, 0usize);
        loop {
            let b = &self.blocks[cur];
            if !b.phis.is_empty() {
                let mut vals = Vec::with_capacity(b.phis.len());
                for (dst, inc) in &b.phis {
                    let Some((_, r)) = inc.iter().find(|(p, _)| *p == from) else {
                        bail!("check: a phi without the edge taken");
                    };
                    vals.push((*dst, match r {
                        Rv::S(s) => v[*s],
                        Rv::C(c) => [*c, 0, 0, 0, 0],
                    }));
                }
                for (dst, val) in vals {
                    v[dst] = val;
                }
            }
            for (dst, op) in &b.ops {
                steps += 1;
                let r: [u64; 5] = match op {
                    Op::Int(o, bits, a, c) => {
                        let (x, y) = (mask_to(get(&v, *a), *bits), mask_to(get(&v, *c), *bits));
                        let sh = (y % (*bits as u64).max(1)) as u32;
                        let r = match o {
                            IntOp::Add => x.wrapping_add(y),
                            IntOp::Sub => x.wrapping_sub(y),
                            IntOp::Mul => x.wrapping_mul(y),
                            IntOp::UDiv => if y == 0 { u64::MAX } else { x / y },
                            IntOp::URem => if y == 0 { x } else { x % y },
                            IntOp::SDiv => if y == 0 { u64::MAX } else { sext(x, *bits).wrapping_div(sext(y, *bits)) as u64 },
                            IntOp::SRem => if y == 0 { x } else { sext(x, *bits).wrapping_rem(sext(y, *bits)) as u64 },
                            IntOp::Shl => x << sh,
                            IntOp::LShr => x >> sh,
                            IntOp::AShr => (sext(x, *bits) >> sh) as u64,
                            IntOp::And => x & y,
                            IntOp::Or => x | y,
                            IntOp::Xor => x ^ y,
                        };
                        [mask_to(r, *bits), 0, 0, 0, 0]
                    }
                    Op::ICmp(p, bits, a, c) => {
                        let (x, y) = (mask_to(get(&v, *a), *bits), mask_to(get(&v, *c), *bits));
                        let (sx, sy) = (sext(x, *bits), sext(y, *bits));
                        [match p {
                            0 => x == y,
                            1 => x != y,
                            2 => x > y,
                            3 => x >= y,
                            4 => x < y,
                            5 => x <= y,
                            6 => sx > sy,
                            7 => sx >= sy,
                            8 => sx < sy,
                            _ => sx <= sy,
                        } as u64, 0, 0, 0, 0]
                    }
                    Op::Select(c, a, e) => {
                        let pick = if get(&v, *c) & 1 != 0 { *a } else { *e };
                        match pick {
                            Rv::S(s) => v[s],
                            Rv::C(k) => [k, 0, 0, 0, 0],
                        }
                    }
                    Op::Cast(k, from_bits, to_bits, a) => {
                        let x = get(&v, *a);
                        [match k {
                            Cast::ZExt => mask_to(x, *from_bits),
                            Cast::SExt => mask_to(sext(mask_to(x, *from_bits), *from_bits) as u64, *to_bits),
                            Cast::Trunc => mask_to(x, *to_bits),
                            Cast::Bits => x,
                            Cast::UiToFp => fb(mask_to(x, *from_bits) as f32),
                            Cast::SiToFp => fb(sext(mask_to(x, *from_bits), *from_bits) as f32),
                            Cast::FpToUi => mask_to(f(x) as u64, *to_bits),
                            Cast::FpToSi => mask_to(f(x) as i64 as u64, *to_bits),
                        }, 0, 0, 0, 0]
                    }
                    Op::Extract(a, k) => match a {
                        Rv::S(s) => [v[*s][*k], 0, 0, 0, 0],
                        Rv::C(c) => [mix(*c, *k as u64), 0, 0, 0, 0],
                    },
                    Op::Alloca => [0; 5],
                    Op::Load(p) => v[*p],
                    Op::Store(val, p) => {
                        v[*p] = [get(&v, *val), 0, 0, 0, 0];
                        continue;
                    }
                    Op::Input(sig) => [match get(&v, *sig) {
                        0 => vertex as u64,
                        1 => instance as u64,
                        other => bail!("check: input {other} of a corner vertex shader"),
                    }, 0, 0, 0, 0],
                    Op::Output(sig, row, col, val) => {
                        out.insert((get(&v, *sig), get(&v, *row), get(&v, *col)), get(&v, *val));
                        continue;
                    }
                    Op::Handle(kind, args) => {
                        let h = args.iter().fold(*kind, |h, a| mix(h, get(&v, *a)));
                        [h, 0, 0, 0, 0]
                    }
                    Op::Data(handle, at, step) => {
                        loads += 1;
                        let h = mix(seed, get(&v, *handle));
                        let base = at.iter().fold(0u64, |s, a| s.wrapping_add(mask_to(get(&v, *a), 32)));
                        let word = |k: u64| mix(h, base.wrapping_add(k * step)) & data_mask;
                        [word(0), word(1), word(2), word(3), 0]
                    }
                    Op::Exact(e, args) => {
                        let a = |k: usize| get(&v, args[k]);
                        let (x, y) = (a(0) as u32, if args.len() > 1 { a(1) as u32 } else { 0 });
                        [match e {
                            Exact::UMin => x.min(y) as u64,
                            Exact::UMax => x.max(y) as u64,
                            Exact::IMin => (x as i32).min(y as i32) as u32 as u64,
                            Exact::IMax => (x as i32).max(y as i32) as u32 as u64,
                            Exact::CountBits => x.count_ones() as u64,
                            Exact::Bfrev => x.reverse_bits() as u64,
                            Exact::FirstLo => if x == 0 { 0xffff_ffff } else { x.trailing_zeros() as u64 },
                            Exact::FirstHi => if x == 0 { 0xffff_ffff } else { x.leading_zeros() as u64 },
                            Exact::IMad => x.wrapping_mul(y).wrapping_add(a(2) as u32) as u64,
                        }, 0, 0, 0, 0]
                    }
                    Op::Other(shape, args) => {
                        let h = args.iter().fold(*shape, |h, a| match a {
                            Rv::S(s) => v[*s].iter().fold(h, |h, w| mix(h, *w)),
                            Rv::C(c) => mix(h, *c),
                        });
                        [mix(h, 0) & 0xffff_ffff, mix(h, 1) & 0xffff_ffff, mix(h, 2) & 0xffff_ffff, mix(h, 3) & 0xffff_ffff, 0]
                    }
                };
                if *dst != NONE {
                    v[*dst] = r;
                }
            }
            if steps > 4_000_000 {
                bail!("check: a vertex that does not end");
            }
            from = cur;
            cur = match &b.term {
                PTerm::Ret => return Ok((out, [steps, loads])),
                PTerm::Br(t) => *t,
                PTerm::Cond(c, t, e) => if get(&v, *c) & 1 != 0 { *t } else { *e },
            };
        }
    }
}

fn constant(t: &str) -> u64 {
    match t {
        "true" => return 1,
        "false" | "undef" | "zeroinitializer" | "null" => return 0,
        _ => {}
    }
    if let Some(h) = t.strip_prefix("0x") {
        // A float written as the bits of a double.
        if let Ok(b) = u64::from_str_radix(h, 16) {
            return fb(f64::from_bits(b) as f32);
        }
    }
    if let Ok(i) = t.parse::<i64>() {
        return i as u64;
    }
    if let Ok(x) = t.parse::<f64>() {
        return fb(x as f32);
    }
    hash_str(t)
}

fn compile_op(rhs: &str, has_dst: bool, rv: &dyn Fn(&str) -> Rv, arg: &dyn Fn(&str) -> Rv, slot: &HashMap<&str, usize>) -> R<Op> {
    // Anything not run for what it is: a fixed function of its form (its text with the values taken out)
    // and of its values, in their order.
    let other = |rhs: &str| -> Op {
        let mut vals = vec![];
        let shape = re!(r"%[\w.$-]+").replace_all(rhs, |c: &regex::Captures| {
            match slot.get(&c[0][1..]) {
                Some(&s) => {
                    vals.push(Rv::S(s));
                    "%".to_string()
                }
                None => c[0].to_string(),
            }
        });
        Op::Other(hash_str(&shape), vals)
    };
    if let Some(c) = re!(r"^(add|sub|mul|udiv|sdiv|urem|srem|shl|lshr|ashr|and|or|xor) (?:(?:nuw|nsw|exact) )*(i\d+) ([^,]+), (\S+)$").captures(rhs) {
        let o = match &c[1] {
            "add" => IntOp::Add,
            "sub" => IntOp::Sub,
            "mul" => IntOp::Mul,
            "udiv" => IntOp::UDiv,
            "sdiv" => IntOp::SDiv,
            "urem" => IntOp::URem,
            "srem" => IntOp::SRem,
            "shl" => IntOp::Shl,
            "lshr" => IntOp::LShr,
            "ashr" => IntOp::AShr,
            "and" => IntOp::And,
            "or" => IntOp::Or,
            _ => IntOp::Xor,
        };
        if let Some(bits) = bits_of(&c[2]) {
            return Ok(Op::Int(o, bits, rv(&c[3]), rv(&c[4])));
        }
    }
    if let Some(c) = re!(r"^icmp (\w+) (i\d+) ([^,]+), (\S+)$").captures(rhs) {
        let p = match &c[1] {
            "eq" => 0,
            "ne" => 1,
            "ugt" => 2,
            "uge" => 3,
            "ult" => 4,
            "ule" => 5,
            "sgt" => 6,
            "sge" => 7,
            "slt" => 8,
            "sle" => 9,
            _ => bail!("check: icmp {}", &c[1]),
        };
        if let Some(bits) = bits_of(&c[2]) {
            return Ok(Op::ICmp(p, bits, rv(&c[3]), rv(&c[4])));
        }
    }
    if let Some(c) = re!(r"^select i1 ([^,]+), \S+ ([^,]+), \S+ (\S+)$").captures(rhs) {
        return Ok(Op::Select(rv(&c[1]), rv(&c[2]), rv(&c[3])));
    }
    if let Some(c) = re!(r"^(zext|sext|trunc|bitcast|uitofp|sitofp|fptoui|fptosi) (\S+) (\S+) to (\S+)$").captures(rhs) {
        let (from, to) = (&c[2], &c[4]);
        let k = match &c[1] {
            "zext" => Cast::ZExt,
            "sext" => Cast::SExt,
            "trunc" => Cast::Trunc,
            "bitcast" => Cast::Bits,
            "uitofp" => Cast::UiToFp,
            "sitofp" => Cast::SiToFp,
            "fptoui" => Cast::FpToUi,
            _ => Cast::FpToSi,
        };
        let known = |t: &str| bits_of(t).or(if t == "float" { Some(32) } else { None });
        if let (Some(fbits), Some(tbits)) = (known(from), known(to)) {
            return Ok(Op::Cast(k, fbits, tbits, rv(&c[3])));
        }
    }
    if let Some(c) = re!(r"^extractvalue \S+ (\S+), (\d+)$").captures(rhs) {
        let k: usize = c[2].parse().unwrap();
        if k < 5 {
            return Ok(Op::Extract(rv(&c[1]), k));
        }
    }
    if re!(r"^alloca i32\b").is_match(rhs) {
        return Ok(Op::Alloca);
    }
    if let Some(c) = re!(r"^load i32, i32\* %([\w.$-]+)(?:, align \d+)?$").captures(rhs) {
        if let Some(&p) = slot.get(&c[1]) {
            return Ok(Op::Load(p));
        }
    }
    if let Some(c) = re!(r"^store i32 (\S+), i32\* %([\w.$-]+)(?:, align \d+)?$").captures(rhs) {
        if let Some(&p) = slot.get(&c[2]) {
            return Ok(Op::Store(rv(&c[1]), p));
        }
    }
    if let Some(c) = re!(r"^call (\S+) @dx\.op\.(\w+)(?:\.(\w+))?\((.*)\)$").captures(rhs) {
        let (name, ov) = (&c[2], c.get(3).map_or("", |m| m.as_str()));
        let args = split_args(&c[4]);
        let a = |k: usize| -> R<Rv> {
            args.get(k).map(|x| arg(x)).ok_or_else(|| ConvertError(format!("check: {name} with {} arguments", args.len())))
        };
        let opcode = args.first().and_then(|x| x.rsplit(' ').next()).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        match (name, ov) {
            ("loadInput", "i32") => return Ok(Op::Input(a(1)?)),
            ("storeOutput", _) => return Ok(Op::Output(a(1)?, a(2)?, a(3)?, a(4)?)),
            ("createHandleFromBinding", _) => return Ok(Op::Handle(1, vec![a(1)?, a(2)?])),
            ("createHandleFromHeap", _) => return Ok(Op::Handle(2, vec![a(1)?, a(2)?])),
            ("annotateHandle", _) => return Ok(Op::Handle(3, vec![a(1)?, a(2)?])),
            ("cbufferLoadLegacy", _) => return Ok(Op::Data(a(1)?, vec![a(2)?], 0x1_0000_0000)),
            ("rawBufferLoad", _) => return Ok(Op::Data(a(1)?, vec![a(2)?, a(3)?], 4)),
            ("bufferLoad", _) | ("textureLoad", _) => return Ok(Op::Data(a(1)?, args[2..].iter().map(|x| arg(x)).collect(), 0x1_0000_0000)),
            _ => {}
        }
        let exact = match (name, ov, opcode) {
            ("binary", "i32", 40) => Some(Exact::UMin),
            ("binary", "i32", 39) => Some(Exact::UMax),
            ("binary", "i32", 38) => Some(Exact::IMin),
            ("binary", "i32", 37) => Some(Exact::IMax),
            ("unaryBits", "i32", 31) => Some(Exact::CountBits),
            ("unaryBits", "i32", 32) => Some(Exact::FirstLo),
            ("unaryBits", "i32", 33) => Some(Exact::FirstHi),
            ("unary", "i32", 30) => Some(Exact::Bfrev),
            ("tertiary", "i32", 48) | ("tertiary", "i32", 49) => Some(Exact::IMad),
            _ => None,
        };
        if let Some(e) = exact {
            return Ok(Op::Exact(e, args[1..].iter().map(|x| arg(x)).collect()));
        }
        if &c[1] == "void" {
            bail!("check: a call with an effect it does not run: {rhs}");
        }
        return Ok(other(rhs));
    }
    if !has_dst {
        bail!("check: an instruction with an effect it does not run: {rhs}");
    }
    Ok(other(rhs))
}

/// What `check` ran.
#[derive(Clone, Copy, Default, Debug)]
pub struct Checked {
    /// Corners run through both shaders.
    pub corners: usize,
    /// Those of a triangle that is drawn (the others are thrown out by both).
    pub drawn: usize,
    /// What the corners ran, as the shaders are written (a driver removes dead code of its own): instructions
    /// and loads, of the plain shader then of the lighter one, for corners not drawn [0] and drawn [1].
    pub ran: [[usize; 4]; 2],
}

/// The lines of the entry function of a module's text, between its braces.
pub fn entry_body(ll: &str) -> R<Vec<String>> {
    let mut out = vec![];
    let mut inside = false;
    for ln in ll.split('\n') {
        if ln.starts_with("define ") {
            if inside || !out.is_empty() {
                bail!("check: more than one function");
            }
            inside = true;
            continue;
        }
        if inside && ln.starts_with('}') {
            inside = false;
            continue;
        }
        if inside {
            out.push(ln.to_string());
        }
    }
    if out.is_empty() {
        bail!("check: no function");
    }
    Ok(out)
}

/// Runs two corner vertex shaders, the plain one and a lighter one, on the same made-up contents of every
/// resource for a sample of corners, and compares each output either stores, bit for bit. `ignore`: output
/// components (signature element, column) the lighter one stores as zero. An error names the first corner
/// that differs.
///
/// The made-up contents: a word at (resource, address) is a fixed function of both; each data set keeps
/// some of its bits (all, then the low 7, 6, ... 1 of each byte), so that counts and indices packed in
/// small fields come out small often enough for triangles to be drawn, whatever the packing.
pub fn check(plain_ll: &str, lite_ll: &str, ignore: &HashSet<(i64, i64)>, slots: u32) -> R<Checked> {
    let plain = Prog::compile(&entry_body(plain_ll)?)?;
    let lite = Prog::compile(&entry_body(lite_ll)?)?;
    let mut done = Checked::default();
    let prims: Vec<u32> = [0u32, 1, 2, 3, 4, 5, 6, 7, 9, 12, 17, 24, 33, 48, 77, 127].into_iter().filter(|p| *p < slots).collect();
    for (k, byte_mask) in [0xffu8, 0x7f, 0x3f, 0x1f, 0x0f, 0x07, 0x03, 0x01].into_iter().enumerate() {
        for round in 0..2u64 {
            let seed = mix(0x6d65_7368_656d_75, (k as u64) * 16 + round);
            let instance = [0u32, 3, 41, 1000][(k + round as usize) % 4];
            for &p in &prims {
                for corner in 0..3 {
                    let vertex = p * 3 + corner;
                    let (a, ran_a) = plain.run(vertex, instance, seed, byte_mask)?;
                    let (b, ran_b) = lite.run(vertex, instance, seed, byte_mask)?;
                    let kept = |m: &BTreeMap<(u64, u64, u64), u64>| -> Vec<((u64, u64, u64), u64)> {
                        m.iter().filter(|(k, _)| !ignore.contains(&(k.0 as i64, k.2 as i64))).map(|(k, v)| (*k, *v)).collect()
                    };
                    let (ka, kb) = (kept(&a), kept(&b));
                    if ka != kb {
                        let what = ka.iter().zip(kb.iter()).find(|(x, y)| x != y)
                            .map(|(x, y)| format!("output {}.{}.{}: {:08x} against {:08x}", x.0.0, x.0.1, x.0.2, x.1, y.1))
                            .unwrap_or_else(|| format!("{} outputs against {}", ka.len(), kb.len()));
                        bail!("check: corner {corner} of primitive {p}, group {instance}, data set {k}.{round}: {what}");
                    }
                    done.corners += 1;
                    let drawn = a.len() > 4 || a.values().next().is_some_and(|x| *x != fb(2.0));
                    if drawn {
                        done.drawn += 1;
                    }
                    for (k, n) in [ran_a[0], ran_a[1], ran_b[0], ran_b[1]].into_iter().enumerate() {
                        done.ran[drawn as usize][k] += n;
                    }
                }
            }
        }
    }
    Ok(done)
}
