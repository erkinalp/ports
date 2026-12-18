//! asm-pack3d.js — the arrangement of an assembly's parts in a box (`asm.pack`; no file version change): the box, gap,
//! turn modes, per-part counts, the fill part and the placed copies; the two-step voxel Packer (box corners, then a
//! cell test of the real surface), `packVolume`, `restorePacker`, `fillWith`, `violations` and `movePlaced`.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const TURN_MODES: [&str; 3] = ["none", "up", "all"];
const EPS: f64 = 1e-7;
const KM: i64 = 131072;
const KO: i64 = 65536;

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `PACK_DEFAULTS()`.
pub fn pack_defaults() -> Value {
    jv::obj(vec![
        ("box", jv::nums(&[200.0, 200.0, 200.0])),
        ("gap", jv::num(2.0)),
        ("turn", "all".into()),
        ("counts", jv::obj(vec![])),
        ("fill", "".into()),
        ("placed", Value::Array(Vec::new())),
    ])
}

/// `readPack(raw, partIds)`: the arrangement from an untrusted file, cleaned (defaults when nothing is given).
pub fn read_pack(raw: Option<&Value>, part_ids: Option<&HashSet<String>>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let mut o = pack_defaults();
    if let Some(b) = raw.get("box").and_then(Value::as_array)
        && b.len() == 3
        && b.iter().all(|v| fin(Some(v), 1.0, 5000.0).is_some())
    {
        jv::set(&mut o, "box", Value::Array(b.clone()));
    }
    if let Some(g) = fin(raw.get("gap"), 0.0, 500.0) {
        jv::set(&mut o, "gap", jv::num(g));
    }
    if let Some(tr) = raw.get("turn").and_then(Value::as_str).filter(|t| TURN_MODES.contains(t)) {
        jv::set(&mut o, "turn", tr.into());
    }
    let pid_ok = |id: &str| id.strip_prefix('p').is_some_and(|n| (1..=9).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()));
    let allowed = |id: &str| part_ids.is_none_or(|ids| ids.contains(id));
    if let Some(counts) = raw.get("counts").and_then(Value::as_object) {
        let mut out = jv::Obj::new();
        for (k, v) in counts.iter().take(2000) {
            if pid_ok(k)
                && allowed(k)
                && let Some(n) = v.as_f64().filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= 10000.0)
            {
                out.insert(k.clone(), jv::num(n));
            }
        }
        jv::set(&mut o, "counts", Value::Object(out));
    }
    if let Some(f) = raw.get("fill").and_then(Value::as_str).filter(|f| pid_ok(f) && allowed(f)) {
        jv::set(&mut o, "fill", f.into());
    }
    let mut placed: Vec<Value> = Vec::new();
    for e in jv::arr(raw.get("placed")).iter().take(20000) {
        if !e.is_object() {
            continue;
        }
        let id = jv::s(e, "id");
        if !pid_ok(id) || !allowed(id) {
            continue;
        }
        let copy = jv::as_num(e.get("copy")).filter(|x| x.fract() == 0.0 && *x >= 1.0);
        let rot = jv::as_num(e.get("rot")).filter(|x| x.fract() == 0.0 && *x >= 0.0 && *x <= 23.0);
        let pos = e.get("pos").and_then(Value::as_array).filter(|a| a.len() == 3 && a.iter().all(|x| fin(Some(x), -1e5, 1e5).is_some()));
        let (Some(copy), Some(rot), Some(pos)) = (copy, rot, pos) else { continue };
        placed.push(jv::obj(vec![("id", id.into()), ("copy", jv::num(copy)), ("rot", jv::num(rot)), ("pos", Value::Array(pos.clone()))]));
    }
    jv::set(&mut o, "placed", Value::Array(placed));
    Some(o)
}

// ------------------------------------------------------------ rotations, orientation, cells

/// `ROT`: all 24 quarter-turn 3×3 matrices (row major), in the JS's generation order, identity first (sorted by trace).
pub fn rotations_all() -> Vec<[f64; 9]> {
    let perms = [[0usize, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let mut out: Vec<[f64; 9]> = Vec::new();
    for p in perms {
        for sx in [1.0, -1.0] {
            for sy in [1.0, -1.0] {
                for sz in [1.0, -1.0] {
                    let mut m = [0.0; 9];
                    m[p[0]] = sx;
                    m[3 + p[1]] = sy;
                    m[6 + p[2]] = sz;
                    let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
                    if det > 0.0 {
                        out.push(m);
                    }
                }
            }
        }
    }
    // JS `sort((a, b) => (b[0]+b[4]+b[8]) - (a[0]+a[4]+a[8]))` is stable and puts the identity (trace 3) first.
    out.sort_by(|a, b| (b[0] + b[4] + b[8]).partial_cmp(&(a[0] + a[4] + a[8])).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// `UP`: the four turnings about the vertical axis.
pub fn rotations_up() -> Vec<[f64; 9]> {
    (0..4)
        .map(|q| {
            let c = [1.0, 0.0, -1.0, 0.0][q];
            let s = [0.0, 1.0, 0.0, -1.0][q];
            [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
        })
        .collect()
}

/// `rotationsFor(turn)`: all 24 for `all`, the 4 up-turns for `up`, else the identity.
pub fn rotations_for(turn: &str) -> Vec<[f64; 9]> {
    match turn {
        "all" => rotations_all(),
        "up" => rotations_up(),
        _ => vec![rotations_up()[0]],
    }
}

/// A triangle's three vertices, or none when the mesh is damaged (an out-of-range index is skipped, never a panic).
fn triangle(p: &[f64], ind: &[u32], f: usize) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
    let pt = |i: usize| -> Option<[f64; 3]> {
        Some([*p.get(i.checked_mul(3)?)?, *p.get(i.checked_mul(3)?.checked_add(1)?)?, *p.get(i.checked_mul(3)?.checked_add(2)?)?])
    };
    let a = usize::try_from(*ind.get(f)?).ok()?;
    let b = usize::try_from(*ind.get(f.checked_add(1)?)?).ok()?;
    let c = usize::try_from(*ind.get(f.checked_add(2)?)?).ok()?;
    Some((pt(a)?, pt(b)?, pt(c)?))
}

/// `volumeOf(P, I)`.
fn volume_of(p: &[f64], ind: &[u32]) -> f64 {
    let mut v = 0.0;
    let mut f = 0usize;
    while f.saturating_add(2) < ind.len() {
        if let Some((a, b, c)) = triangle(p, ind, f) {
            v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        }
        f = f.saturating_add(3);
    }
    v
}

/// `zUpMesh(mesh)`: a part's mesh in its own axes (Y up) → print axes (Z up): (x, y, z) → (x, −z, y).
pub fn z_up_mesh(mesh: &Mesh) -> Mesh {
    let mut positions = vec![0.0; mesh.positions.len()];
    let mut i = 0usize;
    while i.saturating_add(2) < mesh.positions.len() {
        positions[i] = mesh.positions[i];
        positions[i + 1] = -mesh.positions[i + 2];
        positions[i + 2] = mesh.positions[i + 1];
        i = i.saturating_add(3);
    }
    Mesh { positions, indices: mesh.indices.clone() }
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
}

/// A mesh turned by a 3×3 and moved so its box starts at (0, 0, 0), with the turning's index and whether it is a block.
#[derive(Clone, Debug)]
pub struct Oriented {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub size: [f64; 3],
    pub volume: f64,
    pub ri: usize,
    pub block: bool,
}

/// `orient(mesh, R)`: positions moved so the box starts at the origin; `ri` / `block` are set by the caller.
pub fn orient(mesh: &Mesh, r: &[f64; 9]) -> Oriented {
    let n = mesh.positions.len() / 3;
    let mut o = vec![0.0; mesh.positions.len()];
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for i in 0..n {
        for row in 0..3 {
            let v = r[row * 3] * mesh.positions[i * 3]
                + r[row * 3 + 1] * mesh.positions[i * 3 + 1]
                + r[row * 3 + 2] * mesh.positions[i * 3 + 2];
            o[i * 3 + row] = v;
            if v < lo[row] {
                lo[row] = v;
            }
            if v > hi[row] {
                hi[row] = v;
            }
        }
    }
    for i in 0..n {
        for row in 0..3 {
            o[i * 3 + row] -= lo[row];
        }
    }
    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let volume = volume_of(&o, &mesh.indices).abs();
    Oriented { positions: o, indices: mesh.indices.clone(), size, volume, ri: 0, block: false }
}

fn cell_key(i: i64, j: i64, k: i64) -> i64 {
    (i + KO) * KM * KM + (j + KO) * KM + (k + KO)
}

/// `surfaceCells(o, at, c)`: the cells (size c, grid anchored at the world origin) the surface passes through, in
/// first-insertion order (the JS Set's order).
fn surface_cells(o: &Oriented, at: [f64; 3], c: f64) -> Vec<i64> {
    let mut seen: HashSet<i64> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    let h = c / 2.0;
    let mut f = 0usize;
    while f.saturating_add(2) < o.indices.len() {
        if let Some((a, b, d)) = triangle(&o.positions, &o.indices, f) {
            let ax = a[0] + at[0];
            let ay = a[1] + at[1];
            let az = a[2] + at[2];
            let bx = b[0] + at[0];
            let by = b[1] + at[1];
            let bz = b[2] + at[2];
            let cx = d[0] + at[0];
            let cy = d[1] + at[1];
            let cz = d[2] + at[2];
            let l =
                js::hypot3(bx - ax, by - ay, bz - az).max(js::hypot3(cx - ax, cy - ay, cz - az)).max(js::hypot3(cx - bx, cy - by, cz - bz));
            let nf = (l / h).ceil().max(1.0);
            if !nf.is_finite() {
                f = f.saturating_add(3);
                continue;
            }
            let n = nf as i64;
            for u in 0..=n {
                for v in 0..=(n - u) {
                    let s = u as f64 / n as f64;
                    let t = v as f64 / n as f64;
                    let w = 1.0 - s - t;
                    let key = cell_key(
                        ((ax * w + bx * s + cx * t) / c).floor() as i64,
                        ((ay * w + by * s + cy * t) / c).floor() as i64,
                        ((az * w + bz * s + cz * t) / c).floor() as i64,
                    );
                    if seen.insert(key) {
                        out.push(key);
                    }
                }
            }
        }
        f = f.saturating_add(3);
    }
    out
}

/// `unkey(k)`.
pub fn unkey(k: i64) -> [i64; 3] {
    let kk = k % KM;
    let jj = (k.div_euclid(KM)) % KM;
    let ii = k.div_euclid(KM * KM);
    [ii - KO, jj - KO, kk - KO]
}

/// `shiftKey(k, di, dj, dk)`.
pub fn shift_key(k: i64, di: i64, dj: i64, dk: i64) -> i64 {
    k + di * KM * KM + dj * KM + dk
}

// ------------------------------------------------------------ the packer

#[derive(Clone, Debug)]
pub struct CellCache {
    pub base: [f64; 3],
    pub ci: Vec<i64>,
    pub cj: Vec<i64>,
    pub ck: Vec<i64>,
}

#[derive(Clone, Debug)]
pub struct DilCache {
    pub lo: [i64; 3],
    pub n: [i64; 3],
    pub grid: Vec<u8>,
    pub r: i64,
}

/// One placed copy: `{ id, copy, rot, o, lo, hi, volume, cells, off }` plus the dilated-cell cache.
#[derive(Clone, Debug)]
pub struct PlacedRec {
    pub id: String,
    pub copy: f64,
    pub rot: usize,
    pub o: Oriented,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub volume: f64,
    pub cells: Option<CellCache>,
    pub off: [i64; 3],
    pub dil: Option<DilCache>,
}

#[derive(Clone, Debug)]
pub struct PackOpts {
    pub box3: [f64; 3],
    pub gap: f64,
    pub wall_gap: Option<f64>,
    pub turn: String,
    pub tighten: bool,
    pub time_ms: f64,
}

impl Default for PackOpts {
    fn default() -> Self {
        PackOpts { box3: [200.0, 200.0, 200.0], gap: 0.0, wall_gap: None, turn: "none".into(), tighten: true, time_ms: 0.0 }
    }
}

/// `{ id, copy, mesh }`.
#[derive(Clone, Debug)]
pub struct PackPiece {
    pub id: String,
    pub copy: f64,
    pub mesh: Mesh,
}

/// A packer holding an arrangement: the same two-step method, one piece at a time.
#[derive(Clone, Debug)]
pub struct Packer {
    pub box3: [f64; 3],
    pub gap: f64,
    pub wall: f64,
    pub rots: Vec<[f64; 9]>,
    pub tighten: bool,
    pub placed: Vec<PlacedRec>,
    pub points: Vec<[f64; 3]>,
    orients: HashMap<String, Vec<Oriented>>,
    failed: HashSet<String>,
    pub cell: f64,
    pub reach: i64,
    meshes: HashMap<String, Mesh>,
}

fn non_nan_zero(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 0.0 } else { x }
}

fn block_of(volume: f64, size: [f64; 3], positive_only: bool) -> bool {
    let boxvol = size[0] * size[1] * size[2];
    if positive_only {
        volume > 0.0 && (volume - boxvol).abs() <= 1e-6 * volume
    } else {
        (volume - boxvol).abs() <= 1e-6 * js::max(volume, 1e-12)
    }
}

impl Packer {
    /// `new Packer(opts)`.
    pub fn new(opts: &PackOpts) -> Packer {
        let gap = non_nan_zero(opts.gap).max(0.0);
        let wall = match opts.wall_gap {
            None => gap,
            Some(w) => non_nan_zero(w).max(0.0),
        };
        let turn = if opts.turn.is_empty() { "none" } else { opts.turn.as_str() };
        let box3 = opts.box3;
        Packer {
            box3,
            gap,
            wall,
            rots: rotations_for(turn),
            tighten: opts.tighten,
            placed: Vec::new(),
            points: vec![[wall, wall, wall]],
            orients: HashMap::new(),
            failed: HashSet::new(),
            cell: 0.0,
            reach: 0,
            meshes: HashMap::new(),
        }
    }

    /// `setCell(maxDim)`: one cell size for the run: gap/3, but never so fine that a part is more than ~48 cells.
    pub fn set_cell(&mut self, max_dim: f64) {
        let g = self.gap;
        let c = js::max_of([if g > 0.0 { g / 3.0 } else { 0.0 }, max_dim / 48.0, js::max_of(self.box3) / 60000.0, 1e-6]);
        self.cell = c;
        self.reach = if g > 0.0 { (g / c).ceil() as i64 + 1 } else { 0 };
    }

    /// `orientsOf(id, mesh)`: the oriented mesh per turning (deduped for plain blocks), cached by id.
    pub fn orients_of(&mut self, id: &str, mesh: &Mesh) -> &[Oriented] {
        if !self.orients.contains_key(id) {
            self.meshes.insert(id.to_string(), mesh.clone());
            let rots = self.rots.clone();
            let mut l: Vec<Oriented> = Vec::new();
            let mut seen: Vec<String> = Vec::new();
            for (ri, r) in rots.iter().enumerate() {
                let mut o = orient(mesh, r);
                o.ri = ri;
                o.block = block_of(o.volume, o.size, true);
                if o.block {
                    let k = format!("{},{},{}", js::to_fixed(o.size[0], 6), js::to_fixed(o.size[1], 6), js::to_fixed(o.size[2], 6));
                    if seen.contains(&k) {
                        continue;
                    }
                    seen.push(k);
                }
                l.push(o);
            }
            self.orients.insert(id.to_string(), l);
        }
        self.orients.get(id).map_or(&[], Vec::as_slice)
    }

    /// `settle(p, s)`: the corner of the lowest free position for a box of `s` starting at `p` (down, back, left).
    pub fn settle(&self, p: [f64; 3], s: [f64; 3]) -> [f64; 3] {
        let mut q = p;
        let g = self.gap;
        let w = self.wall;
        for _round in 0..6 {
            let mut moved = false;
            for ax in [2usize, 1, 0] {
                let mut to = w;
                let a1 = (ax + 1) % 3;
                let a2 = (ax + 2) % 3;
                for b in &self.placed {
                    if b.hi[ax] + g > q[ax] + EPS {
                        continue;
                    }
                    if q[a1] < b.hi[a1] + g - EPS
                        && b.lo[a1] < q[a1] + s[a1] + g - EPS
                        && q[a2] < b.hi[a2] + g - EPS
                        && b.lo[a2] < q[a2] + s[a2] + g - EPS
                    {
                        to = js::max(to, b.hi[ax] + g);
                    }
                }
                if to < q[ax] - EPS {
                    q[ax] = to;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        q
    }

    /// `boxesOK(lo, hi, skip)`: inside the wall and a gap from every placed box.
    pub fn boxes_ok(&self, lo: [f64; 3], hi: [f64; 3], skip: Option<usize>) -> bool {
        let g = self.gap;
        let w = self.wall;
        for k in 0..3 {
            if lo[k] < w - EPS || hi[k] > self.box3[k] - w + EPS {
                return false;
            }
        }
        for (i, b) in self.placed.iter().enumerate() {
            if skip == Some(i) {
                continue;
            }
            if hi[0] <= b.lo[0] - g + EPS
                || b.hi[0] <= lo[0] - g + EPS
                || hi[1] <= b.lo[1] - g + EPS
                || b.hi[1] <= lo[1] - g + EPS
                || hi[2] <= b.lo[2] - g + EPS
                || b.hi[2] <= lo[2] - g + EPS
            {
                continue;
            }
            return false;
        }
        true
    }

    /// `tryAt(id, mesh, p)`: the best turning at the corner `p`, or none.
    fn try_at(&mut self, id: &str, mesh: &Mesh, p: [f64; 3]) -> Option<(usize, [f64; 3], [f64; 3])> {
        self.orients_of(id, mesh);
        let n = self.orients.get(id).map_or(0, Vec::len);
        let mut best: Option<(usize, [f64; 3], [f64; 3], f64)> = None;
        for k in 0..n {
            let Some(o) = self.orients.get(id).and_then(|l| l.get(k)) else { continue };
            let s = o.size;
            let q = self.settle(p, s);
            let hi = [q[0] + s[0], q[1] + s[1], q[2] + s[2]];
            if !self.boxes_ok(q, hi, None) {
                continue;
            }
            let area = s[0] * s[1];
            let better = match best {
                None => true,
                Some((_, _, bhi, barea)) => hi[2] < bhi[2] - EPS || ((hi[2] - bhi[2]).abs() <= EPS && area < barea - EPS),
            };
            if better {
                best = Some((k, q, hi, area));
            }
        }
        best.map(|(k, lo, hi, _)| (k, lo, hi))
    }

    /// `fitsEmpty(id, mesh)`: some turning fits the empty box inside the wall gap.
    pub fn fits_empty(&mut self, id: &str, mesh: &Mesh) -> bool {
        let w = self.wall;
        let b = self.box3;
        self.orients_of(id, mesh);
        self.orients.get(id).is_some_and(|l| l.iter().any(|o| (0..3).all(|k| w + o.size[k] <= b[k] - w + EPS)))
    }

    /// Place one piece. Returns its index in `placed`, or none (the id is then marked failed).
    pub fn place(&mut self, id: &str, copy: f64, mesh: &Mesh) -> Option<usize> {
        if self.failed.contains(id) {
            return None;
        }
        if self.cell == 0.0 {
            let md = self.orients_of(id, mesh).first().map_or(0.0, |o| js::max_of(o.size));
            self.set_cell(md);
        }
        self.points.sort_by(|a, b| {
            a[2].partial_cmp(&b[2])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal))
        });
        let mut hit: Option<(usize, [f64; 3], [f64; 3])> = None;
        for pi in 0..self.points.len() {
            let p = self.points[pi];
            if let Some(h) = self.try_at(id, mesh, p) {
                hit = Some(h);
                break;
            }
        }
        let Some((k, lo, hi)) = hit else {
            self.failed.insert(id.to_string());
            return None;
        };
        let Some(o) = self.orients.get(id).and_then(|l| l.get(k)).cloned() else { return None };
        let rot = o.ri;
        let volume = o.volume;
        let is_block = o.block;
        let idx = self.placed.len();
        self.placed.push(PlacedRec { id: id.to_string(), copy, rot, o, lo, hi, volume, cells: None, off: [0, 0, 0], dil: None });
        if self.tighten && (!is_block || self.placed.iter().any(|b| !b.o.block)) {
            self.slide(idx);
        }
        self.add_points(idx);
        Some(idx)
    }

    /// The corner list again from the parts that are placed (after a restore or a hand change).
    pub fn rebuild_points(&mut self) {
        let all = std::mem::take(&mut self.placed);
        self.placed = Vec::new();
        self.points = vec![[self.wall; 3]];
        for r in all {
            self.placed.push(r);
            let idx = self.placed.len().saturating_sub(1);
            self.add_points(idx);
        }
    }

    fn add_points(&mut self, ri: usize) {
        let g = self.gap;
        let Some(r) = self.placed.get(ri) else { return };
        let (lo, hi) = (r.lo, r.hi);
        self.points.push([hi[0] + g, lo[1], lo[2]]);
        self.points.push([lo[0], hi[1] + g, lo[2]]);
        self.points.push([lo[0], lo[1], hi[2] + g]);
        let snapshot: Vec<([f64; 3], [f64; 3])> = self.placed.iter().map(|b| (b.lo, b.hi)).collect();
        let box3 = self.box3;
        let mut seen: HashSet<String> = HashSet::new();
        self.points.retain(|p| {
            let k = format!("{},{},{}", js::to_fixed(p[0], 6), js::to_fixed(p[1], 6), js::to_fixed(p[2], 6));
            if seen.contains(&k) {
                return false;
            }
            let dead = snapshot.iter().any(|(lo, hi)| {
                p[0] > lo[0] - g + EPS
                    && p[0] < hi[0] + g - EPS
                    && p[1] > lo[1] - g + EPS
                    && p[1] < hi[1] + g - EPS
                    && p[2] > lo[2] - g + EPS
                    && p[2] < hi[2] + g - EPS
            });
            if dead {
                return false;
            }
            seen.insert(k);
            (0..3).all(|i| p[i] <= box3[i])
        });
    }

    fn cells_of(&mut self, ri: usize) {
        if self.placed.get(ri).is_none_or(|r| r.cells.is_some()) {
            return;
        }
        let cell = self.cell;
        let keys = match self.placed.get(ri) {
            Some(r) => surface_cells(&r.o, r.lo, cell),
            None => return,
        };
        let mut ci = Vec::with_capacity(keys.len());
        let mut cj = Vec::with_capacity(keys.len());
        let mut ck = Vec::with_capacity(keys.len());
        for k in keys {
            let u = unkey(k);
            ci.push(u[0]);
            cj.push(u[1]);
            ck.push(u[2]);
        }
        if let Some(r) = self.placed.get_mut(ri) {
            r.cells = Some(CellCache { base: r.lo, ci, cj, ck });
            r.off = [0, 0, 0];
        }
    }

    /// `dilatedOf(b)`: b's cells grown by the reach in every direction, as a small grid in b's own cell frame.
    fn ensure_dil(&mut self, bi: usize) {
        let r = self.reach;
        if self.placed.get(bi).and_then(|b| b.dil.as_ref()).is_some_and(|d| d.r == r) {
            return;
        }
        self.cells_of(bi);
        let Some((ci, cj, ck)) = self.placed.get(bi).and_then(|b| b.cells.as_ref()).map(|c| (c.ci.clone(), c.cj.clone(), c.ck.clone()))
        else {
            return;
        };
        if ci.is_empty() {
            if let Some(b) = self.placed.get_mut(bi) {
                b.dil = Some(DilCache { lo: [0; 3], n: [0; 3], grid: Vec::new(), r });
            }
            return;
        }
        let mut lo = [i64::MAX; 3];
        let mut hi = [i64::MIN; 3];
        for q in 0..ci.len() {
            let v = [ci[q], cj[q], ck[q]];
            for k in 0..3 {
                if v[k] < lo[k] {
                    lo[k] = v[k];
                }
                if v[k] > hi[k] {
                    hi[k] = v[k];
                }
            }
        }
        let org = [lo[0] - r, lo[1] - r, lo[2] - r];
        let n = [hi[0] - lo[0] + 1 + 2 * r, hi[1] - lo[1] + 1 + 2 * r, hi[2] - lo[2] + 1 + 2 * r];
        let n0 = usize::try_from(n[0]).unwrap_or(0);
        let n1 = usize::try_from(n[1]).unwrap_or(0);
        let n2 = usize::try_from(n[2]).unwrap_or(0);
        let total = n0.saturating_mul(n1).saturating_mul(n2);
        let mut grid = vec![0u8; total];
        for q in 0..ci.len() {
            let x = ci[q] - org[0];
            let y = cj[q] - org[1];
            let z = ck[q] - org[2];
            if x >= 0 && y >= 0 && z >= 0 {
                if let (Ok(xu), Ok(yu), Ok(zu)) = (usize::try_from(x), usize::try_from(y), usize::try_from(z))
                    && xu < n0
                    && yu < n1
                    && zu < n2
                {
                    let idx = xu.saturating_mul(n1).saturating_add(yu).saturating_mul(n2).saturating_add(zu);
                    if let Some(g) = grid.get_mut(idx) {
                        *g = 1;
                    }
                }
            }
        }
        if r > 0 {
            for ax in 0..3 {
                let mut out = vec![0u8; grid.len()];
                let strides = [n1.saturating_mul(n2), n2, 1];
                let stride = strides[ax];
                let lens = [n0, n1, n2];
                let len = lens[ax];
                let o1 = (ax + 1) % 3;
                let o2 = (ax + 2) % 3;
                let st1 = strides[o1];
                let st2 = strides[o2];
                let ru = usize::try_from(r).unwrap_or(0);
                for u in 0..lens[o1] {
                    for v in 0..lens[o2] {
                        let base = u.saturating_mul(st1).saturating_add(v.saturating_mul(st2));
                        let mut cnt: i32 = 0;
                        for t in 0..len.min(ru) {
                            if let Some(g) = grid.get(base.saturating_add(t.saturating_mul(stride))) {
                                cnt = cnt.saturating_add(*g as i32);
                            }
                        }
                        for t in 0..len {
                            if t.saturating_add(ru) < len {
                                if let Some(g) = grid.get(base.saturating_add(t.saturating_add(ru).saturating_mul(stride))) {
                                    cnt = cnt.saturating_add(*g as i32);
                                }
                            }
                            if t >= ru.saturating_add(1) {
                                if let Some(g) =
                                    grid.get(base.saturating_add(t.saturating_sub(ru).saturating_sub(1).saturating_mul(stride)))
                                {
                                    cnt = cnt.saturating_sub(*g as i32);
                                }
                            }
                            if cnt > 0 {
                                if let Some(o) = out.get_mut(base.saturating_add(t.saturating_mul(stride))) {
                                    *o = 1;
                                }
                            }
                        }
                    }
                }
                grid = out;
            }
        }
        if let Some(b) = self.placed.get_mut(bi) {
            b.dil = Some(DilCache { lo: org, n, grid, r });
        }
    }

    /// `cellsClear(a, b, aoff)`: a's cells (shifted by `aoff`) against b's dilated grid.
    fn cells_clear(&mut self, ai: usize, bi: usize, aoff: [i64; 3]) -> bool {
        self.cells_of(ai);
        self.ensure_dil(bi);
        let (Some(a), Some(b)) = (self.placed.get(ai), self.placed.get(bi)) else { return true };
        let (Some(c), Some(d)) = (a.cells.as_ref(), b.dil.as_ref()) else { return true };
        let rx = aoff[0] - b.off[0] - d.lo[0];
        let ry = aoff[1] - b.off[1] - d.lo[1];
        let rz = aoff[2] - b.off[2] - d.lo[2];
        let (nx, ny, nz) = (d.n[0], d.n[1], d.n[2]);
        if nx <= 0 || ny <= 0 || nz <= 0 {
            return true;
        }
        for q in 0..c.ci.len() {
            let x = c.ci[q] + rx;
            let y = c.cj[q] + ry;
            let z = c.ck[q] + rz;
            if x < 0 || y < 0 || z < 0 || x >= nx || y >= ny || z >= nz {
                continue;
            }
            let idx = (x * ny + y) * nz + z;
            if let Ok(u) = usize::try_from(idx)
                && d.grid.get(u).copied().unwrap_or(0) != 0
            {
                return false;
            }
        }
        true
    }

    /// `pairOK(a, b, ahi, alo, aoff)`: boxes first, then the cell test.
    fn pair_ok(&mut self, ai: usize, bi: usize, ahi: [f64; 3], alo: [f64; 3], aoff: [i64; 3]) -> bool {
        let g = self.gap;
        let (Some(a), Some(b)) = (self.placed.get(ai), self.placed.get(bi)) else { return true };
        let (blo, bhi, ablock, bblock) = (b.lo, b.hi, a.o.block, b.o.block);
        if ahi[0] <= blo[0] - g + EPS
            || bhi[0] <= alo[0] - g + EPS
            || ahi[1] <= blo[1] - g + EPS
            || bhi[1] <= alo[1] - g + EPS
            || ahi[2] <= blo[2] - g + EPS
            || bhi[2] <= alo[2] - g + EPS
        {
            return true;
        }
        if ablock && bblock {
            return false;
        }
        self.cells_clear(ai, bi, aoff)
    }

    /// `sweptOK(r, b, lo, hi, off)` for a jump of several cells.
    fn swept_ok(&mut self, ri: usize, bi: usize, lo: [f64; 3], hi: [f64; 3], off: [i64; 3]) -> bool {
        let g = self.gap;
        let (Some(r), Some(b)) = (self.placed.get(ri), self.placed.get(bi)) else { return true };
        let (rlo, rhi, blo, bhi) = (r.lo, r.hi, b.lo, b.hi);
        let sl = [js::min(lo[0], rlo[0]), js::min(lo[1], rlo[1]), js::min(lo[2], rlo[2])];
        let sh = [js::max(hi[0], rhi[0]), js::max(hi[1], rhi[1]), js::max(hi[2], rhi[2])];
        if sh[0] <= blo[0] - g + EPS
            || bhi[0] <= sl[0] - g + EPS
            || sh[1] <= blo[1] - g + EPS
            || bhi[1] <= sl[1] - g + EPS
            || sh[2] <= blo[2] - g + EPS
            || bhi[2] <= sl[2] - g + EPS
        {
            return true;
        }
        let roff = self.placed.get(ri).map_or([0; 3], |r| r.off);
        self.cells_clear(ri, bi, off) && self.cells_clear(ri, bi, roff)
    }

    /// Slide a shaped part one cell at a time: down, back, left, repeated, while every pair stays in order.
    fn slide(&mut self, ri: usize) {
        let c = self.cell;
        let w = self.wall;
        self.cells_of(ri);
        for _round in 0..3 {
            let mut moved = false;
            for ax in [2usize, 1, 0] {
                let mut jump = (2 * self.reach + 1).max(1);
                while jump >= 1 {
                    let Some(r) = self.placed.get(ri) else { return };
                    let mut lo = r.lo;
                    let mut hi = r.hi;
                    let mut off = r.off;
                    let d = c * jump as f64;
                    lo[ax] -= d;
                    hi[ax] -= d;
                    off[ax] -= jump;
                    let mut good = lo[ax] >= w - EPS;
                    if good {
                        let n = self.placed.len();
                        for bi in 0..n {
                            if bi == ri {
                                continue;
                            }
                            let ok = if jump == 1 { self.pair_ok(ri, bi, hi, lo, off) } else { self.swept_ok(ri, bi, lo, hi, off) };
                            if !ok {
                                good = false;
                                break;
                            }
                        }
                    }
                    if good {
                        if let Some(r) = self.placed.get_mut(ri) {
                            r.lo = lo;
                            r.hi = hi;
                            r.off = off;
                        }
                        moved = true;
                    } else if jump > 1 {
                        jump = (jump >> 1).max(1);
                    } else {
                        jump = 0;
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }

    /// The oriented mesh of a placement at its place (print axes).
    pub fn mesh_of(&self, ri: usize) -> Option<Mesh> {
        let r = self.placed.get(ri)?;
        let mut positions = r.o.positions.clone();
        let mut i = 0usize;
        while i.saturating_add(2) < positions.len() {
            positions[i] += r.lo[0];
            positions[i + 1] += r.lo[1];
            positions[i + 2] += r.lo[2];
            i = i.saturating_add(3);
        }
        Some(Mesh { positions, indices: r.o.indices.clone() })
    }

    /// `summarize(pk, notFitted)`: the placed records, the height, the volume and the fill.
    pub fn summarize(&self, not_fitted: &[Value]) -> Value {
        let mut placed: Vec<Value> = Vec::new();
        let mut height = 0.0f64;
        let mut vol = 0.0f64;
        for r in &self.placed {
            let turn = self.rots.get(r.rot).map_or(Value::Null, |m| jv::nums(m));
            placed.push(jv::obj(vec![
                ("id", Value::String(r.id.clone())),
                ("copy", jv::num(r.copy)),
                ("rot", jv::num(r.rot as f64)),
                ("pos", jv::nums(&r.lo)),
                ("size", jv::nums(&r.o.size)),
                ("turn", turn),
            ]));
            height = js::max(height, r.lo[2] + r.o.size[2]);
            vol += r.volume;
        }
        let box_vol = self.box3[0] * self.box3[1] * self.box3[2];
        jv::obj(vec![
            ("placed", Value::Array(placed)),
            ("notFitted", Value::Array(not_fitted.to_vec())),
            ("height", jv::num(height)),
            ("volume", jv::num(vol)),
            ("filled", jv::num(if box_vol > 0.0 { vol / box_vol } else { 0.0 })),
            ("box", jv::nums(&self.box3)),
            ("gap", jv::num(self.gap)),
            ("cell", jv::num(self.cell)),
            ("packer", self.to_json()),
        ])
    }

    /// A serializable view of the packer (the JS `summarize` returns the object itself, whose Maps and Sets do not
    /// serialize; this keeps the arrays, the cell size and the placed records).
    pub fn to_json(&self) -> Value {
        let placed: Vec<Value> = self
            .placed
            .iter()
            .map(|r| {
                jv::obj(vec![
                    ("id", Value::String(r.id.clone())),
                    ("copy", jv::num(r.copy)),
                    ("rot", jv::num(r.rot as f64)),
                    ("lo", jv::nums(&r.lo)),
                    ("hi", jv::nums(&r.hi)),
                    ("size", jv::nums(&r.o.size)),
                    ("volume", jv::num(r.volume)),
                    ("off", jv::nums(&[r.off[0] as f64, r.off[1] as f64, r.off[2] as f64])),
                    ("block", Value::Bool(r.o.block)),
                    ("cells", r.cells.as_ref().map_or(Value::Null, |c| jv::num(c.ci.len() as f64))),
                ])
            })
            .collect();
        let points: Vec<Value> = self.points.iter().map(|p| jv::nums(p)).collect();
        let failed: Vec<Value> = self.failed.iter().map(|s| Value::String(s.clone())).collect();
        let rots: Vec<Value> = self.rots.iter().map(|m| jv::nums(m)).collect();
        jv::obj(vec![
            ("box", jv::nums(&self.box3)),
            ("gap", jv::num(self.gap)),
            ("wall", jv::num(self.wall)),
            ("cell", jv::num(self.cell)),
            ("reach", jv::num(self.reach as f64)),
            ("tighten", Value::Bool(self.tighten)),
            ("rots", Value::Array(rots)),
            ("placed", Value::Array(placed)),
            ("points", Value::Array(points)),
            ("failed", Value::Array(failed)),
        ])
    }

    /// `violations(pk)`: the placements outside the box, or nearer than the gap to another (by boxes, then cells).
    pub fn violations(&mut self) -> Vec<usize> {
        let mut bad: Vec<usize> = Vec::new();
        let g = self.gap;
        let w = self.wall;
        let b = self.box3;
        for (i, r) in self.placed.iter().enumerate() {
            if (0..3).any(|k| r.lo[k] < w - EPS || r.hi[k] > b[k] - w + EPS) {
                bad.push(i);
            }
        }
        let n = self.placed.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let (Some(ri), Some(rj)) = (self.placed.get(i), self.placed.get(j)) else { continue };
                let (ahi, alo, aoff) = (ri.hi, ri.lo, ri.off);
                let _ = rj;
                let _ = g;
                if !self.pair_ok(i, j, ahi, alo, aoff) {
                    bad.push(i);
                    bad.push(j);
                }
            }
        }
        bad.sort_unstable();
        bad.dedup();
        bad
    }

    /// `movePlaced(pk, i, { lo, rot })`: by hand, optionally to another turning (index, or −1 for the next). The gap is
    /// not forced; the turning is oriented from the packer's mesh.
    pub fn move_placed(&mut self, i: usize, lo: Option<[f64; 3]>, rot: Option<i64>) -> Option<()> {
        if i >= self.placed.len() {
            return None;
        }
        if let Some(rot) = rot {
            let cur = self.placed.get(i)?.rot;
            let nr = if rot < 0 {
                cur.saturating_add(1) % self.rots.len()
            } else {
                usize::try_from(rot).ok()?.min(self.rots.len().saturating_sub(1))
            };
            let mesh = self.meshes.get(&self.placed.get(i)?.id)?.clone();
            let rmat = *self.rots.get(nr)?;
            let mut o = orient(&mesh, &rmat);
            o.ri = nr;
            o.block = block_of(o.volume, o.size, false);
            let osz = o.size;
            let r = self.placed.get_mut(i)?;
            let c = [(r.lo[0] + r.hi[0]) / 2.0, (r.lo[1] + r.hi[1]) / 2.0, (r.lo[2] + r.hi[2]) / 2.0];
            let old_z = r.lo[2];
            r.o = o;
            r.rot = nr;
            r.cells = None;
            r.dil = None;
            r.off = [0, 0, 0];
            r.lo = [c[0] - osz[0] / 2.0, c[1] - osz[1] / 2.0, old_z];
            r.hi = [r.lo[0] + osz[0], r.lo[1] + osz[1], r.lo[2] + osz[2]];
        }
        if let Some(lo) = lo {
            let r = self.placed.get_mut(i)?;
            let s = r.o.size;
            r.lo = lo;
            r.hi = [lo[0] + s[0], lo[1] + s[1], lo[2] + s[2]];
            r.cells = None;
            r.dil = None;
            r.off = [0, 0, 0];
        }
        Some(())
    }
}

fn volume_of_piece(m: &Mesh) -> f64 {
    let o = orient(m, &rotations_for("none")[0]);
    o.size[0] * o.size[1] * o.size[2]
}

fn not_fitted_entry(id: &str, copy: f64, reason: &str) -> Value {
    jv::obj(vec![("id", Value::String(id.to_string())), ("copy", jv::num(copy)), ("reason", Value::String(reason.to_string()))])
}

/// Hooks `packVolume` takes: the clock, the stop test and the progress callback.
pub struct PackHooks<'a> {
    pub now: Option<&'a mut dyn FnMut() -> f64>,
    pub stop: Option<&'a mut dyn FnMut() -> bool>,
    pub on_progress: Option<&'a mut dyn FnMut(usize, usize, usize, &Packer)>,
}

impl<'a> Default for PackHooks<'a> {
    fn default() -> Self {
        PackHooks { now: None, stop: None, on_progress: None }
    }
}

/// `packVolume(pieces, opts)`: the pieces sorted by volume (largest first), each placed at the lowest free corner.
pub fn pack_volume(pieces: &[PackPiece], opts: &PackOpts) -> Value {
    let mut hooks = PackHooks::default();
    pack_volume_with(pieces, opts, &mut hooks)
}

/// `packVolume` with the JS's clock / stop / progress hooks.
pub fn pack_volume_with(pieces: &[PackPiece], opts: &PackOpts, hooks: &mut PackHooks<'_>) -> Value {
    let mut pk = Packer::new(opts);
    let start = match hooks.now.as_mut() {
        Some(now) => now(),
        None => 0.0,
    };
    let limit = if opts.time_ms > 0.0 { opts.time_ms } else { f64::INFINITY };
    let vols: Vec<f64> = pieces.iter().map(|p| volume_of_piece(&p.mesh)).collect();
    let mut list: Vec<usize> = (0..pieces.len()).collect();
    list.sort_by(|&a, &b| {
        let (pa, pb) = (&pieces[a], &pieces[b]);
        let c = vols.get(b).zip(vols.get(a)).and_then(|(vb, va)| vb.partial_cmp(va)).unwrap_or(std::cmp::Ordering::Equal);
        if c != std::cmp::Ordering::Equal {
            return c;
        }
        let c = pa.id.cmp(&pb.id);
        if c != std::cmp::Ordering::Equal {
            return c;
        }
        let ca = non_nan_zero(pa.copy);
        let cb = non_nan_zero(pb.copy);
        ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.cmp(&b))
    });
    let mut max_dim = 0.0f64;
    for &i in &list {
        let Some(p) = pieces.get(i) else { continue };
        let size = pk.orients_of(&p.id, &p.mesh).first().map_or([0.0; 3], |o| o.size);
        max_dim = js::max_of([max_dim, size[0], size[1], size[2]]);
    }
    let box_max = js::max_of(pk.box3);
    pk.set_cell(js::min(max_dim, box_max));
    let mut not_fitted: Vec<Value> = Vec::new();
    let mut stopped = false;
    let total = list.len();
    for (n, &i) in list.iter().enumerate() {
        let Some(p) = pieces.get(i) else { continue };
        if !stopped {
            if let Some(now) = hooks.now.as_mut() {
                if now() - start > limit {
                    stopped = true;
                }
            }
        }
        if !stopped {
            if let Some(stop) = hooks.stop.as_mut() {
                if stop() {
                    stopped = true;
                }
            }
        }
        if stopped {
            not_fitted.push(not_fitted_entry(&p.id, p.copy, "time"));
            continue;
        }
        if !pk.fits_empty(&p.id, &p.mesh) {
            not_fitted.push(not_fitted_entry(&p.id, p.copy, "toobig"));
            continue;
        }
        let r = pk.place(&p.id, p.copy, &p.mesh);
        if r.is_none() {
            not_fitted.push(not_fitted_entry(&p.id, p.copy, "full"));
        }
        if n % 5 == 4 || n == total.saturating_sub(1) {
            if let Some(cb) = hooks.on_progress.as_mut() {
                cb(n + 1, total, pk.placed.len(), &pk);
            }
        }
    }
    pk.summarize(&not_fitted)
}

/// `restorePacker(opts, meshes, placed, cell)`: a packer holding an arrangement that was kept or came from the worker.
pub fn restore_packer(opts: &PackOpts, meshes: &HashMap<String, Mesh>, placed: &[Value], cell: f64) -> Packer {
    let mut pk = Packer::new(opts);
    let identity_rot = rotations_for("none")[0];
    let mut max_dim = 0.0f64;
    for m in meshes.values() {
        let size = orient(m, &identity_rot).size;
        max_dim = js::max_of([max_dim, size[0], size[1], size[2]]);
    }
    if cell > 0.0 {
        pk.cell = cell;
        pk.reach = if pk.gap > 0.0 { (pk.gap / cell).ceil() as i64 + 1 } else { 0 };
    } else {
        let box_max = js::max_of(pk.box3);
        pk.set_cell(js::min(max_dim, box_max));
    }
    for e in placed {
        let id = jv::s(e, "id");
        let Some(mesh) = meshes.get(id) else { continue };
        pk.meshes.insert(id.to_string(), mesh.clone());
        let rot_num = jv::as_num(e.get("rot")).unwrap_or(0.0);
        let rot_i = if rot_num.is_finite() { rot_num.trunc() as i64 } else { 0 };
        let len = pk.rots.len();
        let ri = usize::try_from(rot_i.max(0)).unwrap_or(0).min(len.saturating_sub(1));
        let mut o = orient(mesh, &pk.rots[ri]);
        o.ri = ri;
        o.block = block_of(o.volume, o.size, true);
        let pos = jv::arr(e.get("pos"));
        let (Some(x), Some(y), Some(z)) = (jv::as_num(pos.first()), jv::as_num(pos.get(1)), jv::as_num(pos.get(2))) else {
            continue;
        };
        let lo = [x, y, z];
        let hi = [lo[0] + o.size[0], lo[1] + o.size[1], lo[2] + o.size[2]];
        let copy = jv::as_num(e.get("copy")).unwrap_or(0.0);
        let volume = o.volume;
        pk.placed.push(PlacedRec { id: id.to_string(), copy, rot: ri, o, lo, hi, volume, cells: None, off: [0, 0, 0], dil: None });
    }
    pk.rebuild_points();
    pk
}

/// `fillWith(pk, piece, start, max)`: copies of one part added one by one until the next does not fit (or `max` copies).
/// Returns the indexes of the new placements.
pub fn fill_with(pk: &mut Packer, piece: &PackPiece, start: f64, max: i64) -> Vec<usize> {
    let mut added: Vec<usize> = Vec::new();
    if !pk.fits_empty(&piece.id, &piece.mesh) {
        return added;
    }
    pk.failed.remove(&piece.id);
    pk.rebuild_points();
    let end = start + max as f64;
    let mut c = start;
    while c < end {
        match pk.place(&piece.id, c, &piece.mesh) {
            Some(idx) => added.push(idx),
            None => break,
        }
        c += 1.0;
    }
    added
}

// ------------------------------------------------------------ what a file keeps (asm.pack; older readers ignore the key)

/// The packing solver's post-processing over a JSON packer snapshot (`summarize`, `violations`, `movePlaced` on plain
/// records). The live solver is [`Packer`], whose own methods run the cell-aware pair test.
pub fn summarize(pk: &Value, not_fitted: &[Value]) -> Value {
    let mut placed: Vec<Value> = Vec::new();
    let mut height = 0.0f64;
    let mut vol = 0.0f64;
    for r in jv::arr(pk.get("placed")) {
        let lo = jv::arr(r.get("lo"));
        let size = jv::arr(r.get("size"));
        let pos: Vec<Value> = lo.to_vec();
        let sz: Vec<Value> = size.to_vec();
        let mut o = jv::obj(vec![
            ("id", r.get("id").cloned().unwrap_or(Value::Null)),
            ("copy", r.get("copy").cloned().unwrap_or(Value::Null)),
            ("rot", r.get("rot").cloned().unwrap_or(Value::Null)),
            ("pos", Value::Array(pos)),
            ("size", Value::Array(sz)),
        ]);
        if let Some(t) = r.get("turn") {
            jv::set(&mut o, "turn", t.clone());
        }
        if let (Some(h), Some(sz)) = (lo.get(2).and_then(Value::as_f64), size.get(2).and_then(Value::as_f64)) {
            height = js::max(height, h + sz);
        }
        vol += jv::n(r, "volume");
        placed.push(o);
    }
    let b = jv::arr(pk.get("box"));
    let box_vol = b.first().and_then(Value::as_f64).unwrap_or(0.0)
        * b.get(1).and_then(Value::as_f64).unwrap_or(0.0)
        * b.get(2).and_then(Value::as_f64).unwrap_or(0.0);
    jv::obj(vec![
        ("placed", Value::Array(placed)),
        ("notFitted", Value::Array(not_fitted.to_vec())),
        ("height", jv::num(height)),
        ("volume", jv::num(vol)),
        ("filled", jv::num(if box_vol > 0.0 { vol / box_vol } else { 0.0 })),
        ("box", Value::Array(b.to_vec())),
        ("gap", jv::num(jv::n(pk, "gap"))),
        ("cell", jv::num(jv::n(pk, "cell"))),
        ("packer", pk.clone()),
    ])
}

/// `violations(pk)`: the placements outside the box (the wall gap) or nearer than the gap to another (box gap test).
pub fn violations(pk: &Value) -> Vec<usize> {
    const EPS: f64 = 1e-7;
    let g = jv::n(pk, "gap");
    let wall = pk.get("wall").and_then(Value::as_f64).unwrap_or(g);
    let b = jv::arr(pk.get("box"));
    let placed = jv::arr(pk.get("placed"));
    let mut bad: Vec<usize> = Vec::new();
    for (i, r) in placed.iter().enumerate() {
        let lo = jv::arr(r.get("lo"));
        let hi = jv::arr(r.get("hi"));
        for k in 0..3 {
            let l = lo.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let h = hi.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let bk = b.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            if l < wall - EPS || h > bk - wall + EPS {
                bad.push(i);
                break;
            }
        }
    }
    for i in 0..placed.len() {
        for j in i + 1..placed.len() {
            let (a, c) = (&placed[i], &placed[j]);
            let (al, ah, cl, ch) = (jv::arr(a.get("lo")), jv::arr(a.get("hi")), jv::arr(c.get("lo")), jv::arr(c.get("hi")));
            let sep = (0..3).any(|k| {
                let v = |x: &[Value], idx: usize| x.get(idx).and_then(Value::as_f64).unwrap_or(0.0);
                v(ah, k) <= v(cl, k) - g + EPS || v(ch, k) <= v(al, k) - g + EPS
            });
            if !sep {
                bad.push(i);
                bad.push(j);
            }
        }
    }
    bad.sort_unstable();
    bad.dedup();
    bad
}

/// `movePlaced(pk, i, { lo, rot })`: by hand, optionally to another turning (a rotation index, or −1 for the next);
/// the gap is not forced. The turning's new size is not recomputed here (the turn meshes are the packer's).
pub fn move_placed(pk: &mut Value, i: usize, lo: Option<[f64; 3]>, rot: Option<i64>) -> Option<Value> {
    let placed = pk.get_mut("placed").and_then(Value::as_array_mut)?;
    let r = placed.get_mut(i)?;
    if let Some(rot) = rot {
        let cur = jv::as_num(r.get("rot")).unwrap_or(0.0) as i64;
        let nr = if rot < 0 { (cur + 1) % 24.max(1) } else { rot };
        jv::set(r, "rot", jv::num(nr as f64));
    }
    if let Some(lo) = lo {
        let size: Vec<f64> = jv::arr(r.get("size")).iter().filter_map(Value::as_f64).collect();
        jv::set(r, "lo", jv::nums(&lo));
        if size.len() == 3 {
            jv::set(r, "hi", jv::nums(&[lo[0] + size[0], lo[1] + size[1], lo[2] + size[2]]));
        }
    }
    Some(r.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cube(w: f64, d: f64, h: f64) -> Mesh {
        Mesh {
            positions: vec![0.0, 0.0, 0.0, w, 0.0, 0.0, w, d, 0.0, 0.0, d, 0.0, 0.0, 0.0, h, w, 0.0, h, w, d, h, 0.0, d, h],
            indices: vec![0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7],
        }
    }
    fn lprism(h: f64) -> Mesh {
        let lp = [[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 4.0], [0.0, 4.0]];
        let mut positions: Vec<f64> = Vec::new();
        for z in [h, 0.0] {
            for [x, y] in lp {
                positions.extend_from_slice(&[x, y, z]);
            }
        }
        let top = [[0u32, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
        let mut indices: Vec<u32> = Vec::new();
        for t in top {
            indices.extend_from_slice(&t);
        }
        for t in top {
            indices.extend_from_slice(&[t[0] + 6, t[2] + 6, t[1] + 6]);
        }
        for i in 0..6u32 {
            let j = (i + 1) % 6;
            indices.extend_from_slice(&[6 + i, 6 + j, j, 6 + i, j, i]);
        }
        Mesh { positions, indices }
    }
    fn tetra() -> Mesh {
        Mesh {
            positions: vec![0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 2.0],
            indices: vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3],
        }
    }
    fn piece(id: &str, copy: f64, mesh: Mesh) -> PackPiece {
        PackPiece { id: id.into(), copy, mesh }
    }
    fn opts_of(box3: [f64; 3], gap: f64, turn: &str) -> PackOpts {
        PackOpts { box3, gap, wall_gap: None, turn: turn.into(), tighten: true, time_ms: 0.0 }
    }
    fn summary_for_hash(r: &Value) -> Value {
        let get = |k: &str| r.get(k).cloned().unwrap_or(Value::Null);
        jv::obj(vec![
            ("placed", get("placed")),
            ("notFitted", get("notFitted")),
            ("height", get("height")),
            ("volume", get("volume")),
            ("filled", get("filled")),
            ("box", get("box")),
            ("gap", get("gap")),
            ("cell", get("cell")),
        ])
    }
    fn recs(pk: &Packer) -> Value {
        Value::Array(
            pk.placed
                .iter()
                .map(|q| {
                    jv::obj(vec![
                        ("id", Value::String(q.id.clone())),
                        ("copy", jv::num(q.copy)),
                        ("rot", jv::num(q.rot as f64)),
                        ("lo", jv::nums(&q.lo)),
                        ("hi", jv::nums(&q.hi)),
                    ])
                })
                .collect(),
        )
    }
    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    #[test]
    fn pack_settings_read_like_the_js() {
        assert_eq!(pack_defaults(), json!({"box":[200.0,200.0,200.0],"gap":2.0,"turn":"all","counts":{},"fill":"","placed":[]}));
        let mut ids: HashSet<String> = HashSet::new();
        ids.insert("p1".into());
        let raw = json!({
            "box":[180,180,120],"gap":1.5,"turn":"up","counts":{"p1":3,"p2":4,"p9":1,"p1x":2},"fill":"p1",
            "placed":[
                {"id":"p1","copy":2,"rot":5,"pos":[1,2,3]},
                {"id":"p1","copy":0,"rot":5,"pos":[1,2,3]},
                {"id":"p1","copy":1,"rot":24,"pos":[1,2,3]},
                {"id":"p1","copy":1,"rot":1,"pos":[1,2]},
                {"id":"p2","copy":1,"rot":1,"pos":[1,2,3]}
            ]
        });
        let got = read_pack(Some(&raw), Some(&ids)).unwrap_or(Value::Null);
        assert_eq!(jv::arr(got.get("box")).len(), 3);
        assert_eq!(jv::n(&got, "gap"), 1.5);
        assert_eq!(jv::s(&got, "turn"), "up");
        assert_eq!(got.get("counts"), Some(&json!({"p1":3.0})));
        assert_eq!(jv::s(&got, "fill"), "p1");
        assert_eq!(jv::arr(got.get("placed")).len(), 1);
        assert_eq!(jv::arr(got.get("placed")).first().and_then(|p| p.get("copy")).and_then(Value::as_f64), Some(2.0));
        let got = read_pack(Some(&json!({"box":[1,1],"turn":"sideways"})), None).unwrap_or(Value::Null);
        assert_eq!(jv::arr(got.get("box")), &[jv::num(200.0), jv::num(200.0), jv::num(200.0)]);
        assert_eq!(jv::s(&got, "turn"), "all");
        assert!(read_pack(Some(&json!("x")), None).is_none());
    }

    #[test]
    fn pack_summary_violations_and_move_follow_the_js() {
        let mut pk = serde_json::json!({"box":[100,100,100],"gap":2,"wall":2,"cell":10,"placed":[
            {"id":"p1","copy":1,"rot":0,"lo":[2,2,2],"hi":[12,12,12],"size":[10,10,10],"volume":1000.0,"turn":{"pos":1}},
            {"id":"p1","copy":2,"rot":0,"lo":[12,2,2],"hi":[22,12,12],"size":[10,10,10],"volume":1000.0},
            {"id":"p1","copy":3,"rot":0,"lo":[90,2,2],"hi":[100,12,12],"size":[10,10,10],"volume":1000.0}
        ]});
        let out = summarize(&pk, &[serde_json::json!({"id":"p2","copy":1,"reason":"full"})]);
        assert_eq!(jv::arr(out.get("placed")).len(), 3);
        assert_eq!(jv::n(&out, "volume"), 3000.0);
        assert!((jv::n(&out, "filled") - 0.003).abs() < 1e-12);
        assert_eq!(jv::n(&out, "height"), 12.0);
        assert_eq!(
            out.get("placed").and_then(|p| p.get(0)).and_then(|p| p.get("turn")).and_then(|t| t.get("pos")).and_then(Value::as_f64),
            Some(1.0)
        );
        assert_eq!(violations(&pk), vec![0, 1, 2]);
        let moved = move_placed(&mut pk, 1, Some([30.0, 30.0, 30.0]), Some(5)).unwrap_or(Value::Null);
        assert_eq!(jv::n(&moved, "rot"), 5.0);
        assert_eq!(jv::arr(moved.get("hi")).first().and_then(Value::as_f64), Some(40.0));
        assert_eq!(violations(&pk), vec![2]);
    }

    #[test]
    fn packer_rotations_cells_and_basics_follow_the_js() {
        let all = rotations_all();
        assert_eq!(all.len(), 24);
        assert_eq!(all[0], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let up = rotations_up();
        assert_eq!(up.len(), 4);
        assert_eq!(up[0], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(up[1], [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(rotations_for("none").len(), 1);
        assert_eq!(rotations_for("up").len(), 4);
        assert_eq!(rotations_for("all").len(), 24);
        // every matrix is a signed permutation: determinant 1 and orthonormal columns
        for m in &all {
            let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
            assert!((det - 1.0).abs() < 1e-12);
        }
        assert_eq!(z_up_mesh(&Mesh { positions: vec![1.0, 2.0, 3.0], indices: vec![0] }).positions, vec![1.0, -3.0, 2.0]);

        let p = [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 3.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 5.0, 2.0, 0.0, 5.0, 2.0, 3.0, 5.0, 0.0, 3.0, 5.0];
        let idx = [0u32, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7];
        let box_mesh = Mesh { positions: p.to_vec(), indices: idx.to_vec() };
        for r in rotations_all() {
            let o = orient(&box_mesh, &r);
            assert!((o.volume - 30.0).abs() < 1e-9, "vol {}", o.volume);
            let mut s = o.size;
            s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            assert!((s[0] - 2.0).abs() < 1e-9 && (s[1] - 3.0).abs() < 1e-9 && (s[2] - 5.0).abs() < 1e-9, "{:?}", o.size);
        }
        let l = lprism(2.0);
        let o = orient(&l, &rotations_for("none")[0]);
        assert!((o.size[0] - 4.0).abs() < 1e-12 && (o.size[1] - 4.0).abs() < 1e-12 && (o.size[2] - 2.0).abs() < 1e-12);
        assert!((o.volume - 14.0).abs() < 1e-12, "L volume {}", o.volume);
        assert!(!block_of(o.volume, o.size, true));
        let c = cube(10.0, 10.0, 10.0);
        let oc = orient(&c, &rotations_for("none")[0]);
        assert!(block_of(oc.volume, oc.size, true));

        let k = cell_key(1, -2, 3);
        assert_eq!(unkey(k), [1, -2, 3]);
        assert_eq!(shift_key(k, 1, -1, 2), cell_key(2, -3, 5));

        // the constructor's defaults and the cell size rule
        let pk = Packer::new(&PackOpts::default());
        assert_eq!(pk.gap, 0.0);
        assert_eq!(pk.wall, 0.0);
        assert_eq!(pk.rots.len(), 1);
        assert_eq!(pk.points, vec![[0.0, 0.0, 0.0]]);
        let mut pk = Packer::new(&opts_of([60.0, 60.0, 60.0], 2.0, "up"));
        pk.set_cell(10.0);
        assert!((pk.cell - 2.0 / 3.0).abs() < 1e-12, "cell {}", pk.cell);
        assert_eq!(pk.reach, 4); // ceil(2 / (2/3)) + 1
        // a cube walks the corners: wall at first, then one cube + gap along x
        let m = cube(10.0, 10.0, 10.0);
        let mut pk = Packer::new(&opts_of([50.0, 50.0, 50.0], 2.0, "none"));
        let i0 = pk.place("p1", 1.0, &m).unwrap_or(99);
        assert_eq!(i0, 0);
        assert_eq!(pk.placed.first().map(|r| r.lo), Some([2.0, 2.0, 2.0]));
        assert_eq!(pk.placed.first().map(|r| r.rot), Some(0));
        assert_eq!(pk.placed.first().map(|r| r.hi), Some([12.0, 12.0, 12.0]));
        let i1 = pk.place("p1", 2.0, &m).unwrap_or(99);
        assert_eq!(i1, 1);
        assert_eq!(pk.placed.get(1).map(|r| r.lo), Some([14.0, 2.0, 2.0]));
        // a piece larger than the empty box marks its id failed
        let big = cube(60.0, 10.0, 10.0);
        assert!(!pk.fits_empty("p2", &big));
        assert!(pk.place("p2", 1.0, &big).is_none());
        assert!(pk.failed.contains("p2"));
        assert!(pk.place("p2", 1.0, &big).is_none());
        // the cell test: a shaped part gets cells and slides toward the floor
        let mut pk = Packer::new(&opts_of([30.0, 30.0, 30.0], 2.0, "up"));
        let l = lprism(2.0);
        let li = pk.place("p2", 1.0, &l).unwrap_or(99);
        assert_eq!(li, 0);
        let rec = pk.placed.first().unwrap_or_else(|| panic!("placed"));
        assert!(rec.cells.is_some());
        assert_eq!(rec.off, [0, 0, 0]);
        assert_eq!(rec.lo, [2.0, 2.0, 2.0]);
        assert!(pk.violations().is_empty());
    }

    #[test]
    fn packer_matches_the_js_under_node() {
        // the hashes of `node tests/asm_pack_oracle.mjs <js-apps>/partcraft/app/asm-pack3d.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };

        let l = lprism(2.0);
        let pieces_a = vec![
            piece("p1", 1.0, cube(10.0, 10.0, 10.0)),
            piece("p1", 2.0, cube(10.0, 10.0, 10.0)),
            piece("p1", 3.0, cube(10.0, 10.0, 10.0)),
            piece("p2", 1.0, cube(20.0, 10.0, 10.0)),
            piece("p3", 1.0, cube(10.0, 20.0, 30.0)),
        ];
        let r_a = pack_volume(&pieces_a, &opts_of([60.0, 60.0, 60.0], 2.0, "up"));
        check("blocks_up", &summary_for_hash(&r_a), "135ac86e4a8fb693");
        let r_b = pack_volume(&pieces_a, &opts_of([60.0, 60.0, 60.0], 2.0, "all"));
        check("blocks_all", &summary_for_hash(&r_b), "20908b62e47dfd61");

        let pieces_c = vec![
            piece("p1", 1.0, cube(10.0, 10.0, 10.0)),
            piece("p1", 2.0, cube(10.0, 10.0, 10.0)),
            piece("p2", 1.0, lprism(2.0)),
            piece("p2", 2.0, lprism(2.0)),
            piece("p3", 1.0, tetra()),
        ];
        let r_c = pack_volume(&pieces_c, &opts_of([30.0, 30.0, 30.0], 2.0, "up"));
        check("shaped", &summary_for_hash(&r_c), "bd192ffd12a1dafe");

        let mut pieces_d: Vec<PackPiece> = (1..=8).map(|i| piece("p1", i as f64, cube(10.0, 10.0, 10.0))).collect();
        pieces_d.push(piece("p2", 1.0, cube(30.0, 10.0, 10.0)));
        pieces_d.push(piece("p3", 1.0, cube(12.0, 12.0, 12.0)));
        let r_d = pack_volume(&pieces_d, &opts_of([20.0, 20.0, 20.0], 1.0, "up"));
        check("too_big_full", &summary_for_hash(&r_d), "7d97962c52cbef08");
        let reasons: Vec<String> = jv::arr(r_d.get("notFitted")).iter().map(|e| jv::s(e, "reason").to_string()).collect();
        assert!(reasons.iter().any(|r| r == "toobig"));
        assert!(reasons.iter().any(|r| r == "full"));

        let pieces_e: Vec<PackPiece> = (1..=4).map(|i| piece("p1", i as f64, cube(10.0, 10.0, 10.0))).collect();
        let mut t = 0.0f64;
        let mut now = || {
            t += 10.0;
            t
        };
        let mut opts_e = opts_of([50.0, 50.0, 50.0], 2.0, "none");
        opts_e.time_ms = 15.0;
        let mut hooks = PackHooks { now: Some(&mut now), stop: None, on_progress: None };
        let r_e = pack_volume_with(&pieces_e, &opts_e, &mut hooks);
        check("time", &summary_for_hash(&r_e), "d916b30e3e927f00");

        let pieces_s: Vec<PackPiece> = (1..=3).map(|i| piece("p1", i as f64, cube(10.0, 10.0, 10.0))).collect();
        let mut k = 0;
        let mut stop = || {
            k += 1;
            k >= 2
        };
        let mut hooks = PackHooks { now: None, stop: Some(&mut stop), on_progress: None };
        let r_s = pack_volume_with(&pieces_s, &opts_of([50.0, 50.0, 50.0], 2.0, "none"), &mut hooks);
        check("stop", &summary_for_hash(&r_s), "612db52021ea507c");

        let pieces_p: Vec<PackPiece> = (1..=6).map(|i| piece("p1", i as f64, cube(10.0, 10.0, 10.0))).collect();
        let mut log: Vec<Value> = Vec::new();
        {
            let mut cb = |done: usize, total: usize, n: usize, _pk: &Packer| {
                log.push(Value::Array(vec![jv::num(done as f64), jv::num(total as f64), jv::num(n as f64)]));
            };
            let mut hooks = PackHooks { now: None, stop: None, on_progress: Some(&mut cb) };
            let _ = pack_volume_with(&pieces_p, &opts_of([50.0, 50.0, 50.0], 2.0, "none"), &mut hooks);
        }
        check("progress", &Value::Array(log), "abe32524c2b15855");

        let mut meshes: HashMap<String, Mesh> = HashMap::new();
        meshes.insert("p1".into(), cube(10.0, 10.0, 10.0));
        meshes.insert("p2".into(), cube(20.0, 10.0, 10.0));
        meshes.insert("p3".into(), cube(10.0, 10.0, 10.0));
        let opts_base = opts_of([50.0, 50.0, 50.0], 2.0, "up");
        let base = pack_volume(&[piece("p1", 1.0, cube(10.0, 10.0, 10.0)), piece("p2", 1.0, cube(20.0, 10.0, 10.0))], &opts_base);
        let placed_base = jv::arr(base.get("placed")).to_vec();
        let cell = jv::n(&base, "cell");
        let mut pk = restore_packer(&opts_base, &meshes, &placed_base, cell);
        let added = fill_with(&mut pk, &piece("p1", 0.0, cube(10.0, 10.0, 10.0)), 2.0, 10);
        assert!(!added.is_empty());
        assert_eq!(pk.placed.get(added[0]).map(|r| r.copy), Some(2.0));
        for w in added.windows(2) {
            assert_eq!(pk.placed.get(w[1]).map(|r| r.copy), pk.placed.get(w[0]).map(|r| r.copy + 1.0));
        }
        let added_recs: Vec<Value> = added
            .iter()
            .filter_map(|&i| pk.placed.get(i))
            .map(|q| {
                jv::obj(vec![
                    ("id", Value::String(q.id.clone())),
                    ("copy", jv::num(q.copy)),
                    ("rot", jv::num(q.rot as f64)),
                    ("lo", jv::nums(&q.lo)),
                    ("hi", jv::nums(&q.hi)),
                ])
            })
            .collect();
        let points = Value::Array(pk.points.iter().map(|p| jv::nums(p)).collect());
        check(
            "restore_fill",
            &jv::obj(vec![("placed", recs(&pk)), ("added", Value::Array(added_recs)), ("cell", jv::num(pk.cell)), ("points", points)]),
            "10f59da76a8d8668",
        );

        let mut pk2 = restore_packer(&opts_base, &meshes, &placed_base, cell);
        let _ = pk2.move_placed(0, None, Some(-1));
        let _ = pk2.move_placed(1, Some([5.0, 5.0, 5.0]), None);
        assert_eq!(pk2.placed.first().map(|r| r.rot), Some(1));
        assert_eq!(pk2.placed.get(1).map(|r| r.lo), Some([5.0, 5.0, 5.0]));
        let bad2 = pk2.violations();
        assert!(!bad2.is_empty());
        let rots2 = Value::Array(pk2.rots.iter().map(|m| jv::nums(m)).collect());
        check(
            "move_viol",
            &jv::obj(vec![("placed", recs(&pk2)), ("bad", jv::nums(&bad2.iter().map(|&i| i as f64).collect::<Vec<_>>())), ("rots", rots2)]),
            "4a09fb5850753c73",
        );

        let mut pk3 = restore_packer(&opts_base, &meshes, &placed_base, 1.0);
        let bad3 = pk3.violations();
        check(
            "restore_cell",
            &jv::obj(vec![
                ("cell", jv::num(pk3.cell)),
                ("reach", jv::num(pk3.reach as f64)),
                ("placed", recs(&pk3)),
                ("bad", jv::nums(&bad3.iter().map(|&i| i as f64).collect::<Vec<_>>())),
            ]),
            "fb96a9922ec58218",
        );

        let mut meshes_c: HashMap<String, Mesh> = HashMap::new();
        meshes_c.insert("p2".into(), lprism(2.0));
        meshes_c.insert("p3".into(), tetra());
        let opts_c = opts_of([30.0, 30.0, 30.0], 2.0, "up");
        let base_c = pack_volume(&[piece("p2", 1.0, lprism(2.0)), piece("p3", 1.0, tetra())], &opts_c);
        let placed_c = jv::arr(base_c.get("placed")).to_vec();
        let cell_c = jv::n(&base_c, "cell");
        let mut pk_c = restore_packer(&opts_c, &meshes_c, &placed_c, cell_c);
        let bad_c0 = pk_c.violations();
        let _ = pk_c.move_placed(1, Some([0.0, 0.0, 0.0]), None);
        let bad_c1 = pk_c.violations();
        assert!(bad_c0.is_empty());
        assert!(!bad_c1.is_empty());
        check(
            "shaped_viol",
            &jv::obj(vec![
                ("bad0", jv::nums(&bad_c0.iter().map(|&i| i as f64).collect::<Vec<_>>())),
                ("bad1", jv::nums(&bad_c1.iter().map(|&i| i as f64).collect::<Vec<_>>())),
                ("placed", recs(&pk_c)),
            ]),
            "1088dbcaa413b97b",
        );

        check("rot_all", &Value::Array(rotations_for("all").iter().map(|m| jv::nums(m)).collect()), "dd630c4b92a6f231");
        check("rot_up", &Value::Array(rotations_for("up").iter().map(|m| jv::nums(m)).collect()), "005434fa6d3fe8f5");
        check("rot_none", &Value::Array(rotations_for("none").iter().map(|m| jv::nums(m)).collect()), "a18b4c55f5164554");
        check("zup", &jv::nums(&z_up_mesh(&l).positions), "2d96042b9583e1e3");
        let o = orient(&l, &rotations_for("all")[5]);
        let mut o = o;
        o.ri = 5;
        check(
            "orient",
            &jv::obj(vec![
                ("positions", jv::nums(&o.positions)),
                ("size", jv::nums(&o.size)),
                ("volume", jv::num(o.volume)),
                ("indices", Value::Array(o.indices.iter().map(|v| jv::num(f64::from(*v))).collect())),
            ]),
            "905ded53dfe3d84f",
        );

        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
