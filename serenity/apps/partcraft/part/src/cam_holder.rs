//! cam-holder.js — the Manufacture workspace's tool holders (0.15 MW.822), the whole module (DOM-free): the holder
//! record `{name, stickout (mm), shankD (mm) | null, segments [{d0, d1, h}]}`, its untrusted reader [`read_holder`],
//! the first-holder default [`new_holder`], the body discs [`holder_discs`] and the drawing outlines [`tool_outline`].
//!
//! The check: the tool is upright, so a body of revolution meets material exactly when, for some radius r of the body,
//! material within r of the axis stands higher than the lowest point of the body at that radius. The body is a short
//! list of discs (r, height above the tip); for each the highest point of the part within r of the axis is worked out
//! exactly on the part's triangles ([`tri_top_in_disc`], [`part_top`] over XY bins) and, for the stock left, on the
//! simulation's height map ([`stock_top`]). Material above a disc counts even under an overhang: the answer is then
//! "hits", never a false "clear". A cone is cut into discs, each taking the larger radius of its slice (at most 0.1 mm
//! too wide). The holder goes on upward for ever (the spindle above it is not modelled). How far in: `need` = material
//! height − (tip + disc height); the shortest stickout that clears is the present one plus the largest need. The shank
//! is not helped by more stickout, so it is reported on its own. [`create_check`] checks one operation's moves,
//! [`holder_warnings`] gives the sentences for its warning list, [`profile_from_mesh`] reads a holder profile off a
//! part, [`flip_segments`] turns it the other end down, and [`saved_holders`], [`save_holder`] and [`named_holders`]
//! keep the named holders in a [`Storage`] callback (the browser's `localStorage` in the JS).
//!
//! Slice PAR-002 (PartCraft ws-manufacture 2/6) completes the module; slice PAR-001 (1/6) had ported the record
//! reader. `partTop`/`stockTop` keep the JS's per-mesh / per-sim caches as fields of [`Part`] / [`StockSim`], since
//! the JS caches them in WeakMaps keyed by object identity.

use crate::cam_tools::Storage;
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The most segments a holder may have.
pub const HOLDER_SEGMENTS: usize = 8;
/// The holder's size limits (mm): diameter, segment length, stickout.
pub const HOLDER_LIMITS: (f64, f64, f64) = (300.0, 500.0, 500.0);
pub const HOLDERS_KEY: &str = "partcraft.holders";
pub const HOLDERS_MAX: usize = 200;
pub const HOLDERS_BYTES: usize = 500_000;

/// `clean(s, 80)` of cam-holder.js: controls dropped, 80 UTF-16 units at most.
fn clean(v: Option<&Value>) -> String {
    js::slice16(&js::strip_ctrl(&js::str_of(v)), 80)
}

/// `inRange(v, lo, hi, what)`: a finite number inside the range, or the JS range error.
fn in_range(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(t("mfg.tool.err.range", &[("what", F::S(what.to_string()))])),
    }
}

/// `readHolder(j)`: a holder from untrusted data (part files, libraries) — every field range-checked, the segment
/// count capped. → `{name, stickout, shankD, segments: [{d0, d1, h}]}`.
pub fn read_holder(j: Option<&Value>) -> Result<Value, String> {
    let seg_err = || t("mfg.holder.err.segments", &[("max", F::N(HOLDER_SEGMENTS as f64))]);
    let Some(obj) = j.filter(|v| jv::is_obj_like(Some(v))) else { return Err(seg_err()) };
    let Some(segs) = obj.get("segments").and_then(Value::as_array) else { return Err(seg_err()) };
    if segs.is_empty() || segs.len() > HOLDER_SEGMENTS {
        return Err(seg_err());
    }
    let d = t("mfg.holder.diameter", &[]);
    let mut segments = Vec::with_capacity(segs.len());
    for s in segs {
        // `!s || typeof s !== 'object'`: null and primitives are the segment error; arrays fall through to the range
        if s.is_null() || !(s.is_object() || s.is_array()) {
            return Err(seg_err());
        }
        let d0 = in_range(s.get("d0"), 0.0, HOLDER_LIMITS.0, &d)?;
        let d1 = in_range(s.get("d1"), 0.0, HOLDER_LIMITS.0, &d)?;
        let h = in_range(s.get("h"), 0.001, HOLDER_LIMITS.1, &t("mfg.holder.length", &[]))?;
        if !(d0.max(d1) >= 0.1) {
            return Err(t("mfg.tool.err.range", &[("what", F::S(d))]));
        }
        segments.push(jv::obj(vec![("d0", jv::num(d0)), ("d1", jv::num(d1)), ("h", jv::num(h))]));
    }
    let stickout = in_range(j.and_then(|o| o.get("stickout")), 0.1, HOLDER_LIMITS.2, &t("mfg.holder.stickout", &[]))?;
    let shank_d = match j.and_then(|o| o.get("shankD")) {
        None | Some(Value::Null) => Value::Null,
        Some(v) => jv::num(in_range(Some(v), 0.05, HOLDER_LIMITS.0, &t("mfg.holder.shank", &[]))?),
    };
    Ok(jv::obj(vec![
        ("name", clean(j.and_then(|o| o.get("name"))).into()),
        ("stickout", jv::num(stickout)),
        ("shankD", shank_d),
        ("segments", Value::Array(segments)),
    ]))
}

/// Samples per operation at most; a longer path is sampled more coarsely, and the panel says so.
pub const SAMPLE_CAP: usize = 30000;
const RED_CAP: usize = 3000;
const TOL_Z: f64 = 0.02;
const BLOCK: usize = 16;

fn num_of(v: &Value, key: &str) -> f64 {
    jv::as_num(v.get(key)).unwrap_or(f64::NAN)
}
fn pt3(v: Option<&Value>) -> [f64; 3] {
    let a = jv::arr(v);
    [jv::as_num(a.first()).unwrap_or(f64::NAN), jv::as_num(a.get(1)).unwrap_or(f64::NAN), jv::as_num(a.get(2)).unwrap_or(f64::NAN)]
}
fn spt(p: [f64; 3]) -> Value {
    jv::pt3(p)
}
fn pair(v: f64, h: f64) -> Value {
    jv::pt2([v, h])
}

/// A first holder for a tool: a 40 mm cylinder, 40 mm long, the stickout three diameters (at least the flute length).
pub fn new_holder(tool: &Value) -> Value {
    let stickout = js::min(HOLDER_LIMITS.2, js::fixed_num(js::max(num_of(tool, "fluteLen"), 3.0 * num_of(tool, "d")), 3));
    jv::obj(vec![
        ("name", "".into()),
        ("stickout", jv::num(stickout)),
        ("shankD", Value::Null),
        ("segments", Value::Array(vec![jv::obj(vec![("d0", jv::num(40.0)), ("d1", jv::num(40.0)), ("h", jv::num(40.0))])])),
    ])
}

fn tool_holder(tool: &Value) -> Option<&Value> {
    tool.get("holder").filter(|h| h.is_object())
}

/// The body's discs: shank `[{h, r}]` (0 or 1) and holder `[{h, r}]` with r growing with h; h above the tip.
pub fn holder_discs(tool: &Value) -> Value {
    let flute = num_of(tool, "fluteLen");
    let d = num_of(tool, "d");
    let mut shank: Vec<(f64, f64)> = Vec::new();
    let mut holder: Vec<(f64, f64)> = Vec::new();
    let Some(h) = tool_holder(tool) else {
        return jv::obj(vec![("shank", Value::Array(vec![])), ("holder", Value::Array(vec![]))]);
    };
    let stickout = num_of(h, "stickout");
    let shank_d = match h.get("shankD") {
        None | Some(Value::Null) => d,
        Some(v) => jv::as_num(Some(v)).unwrap_or(f64::NAN),
    };
    if stickout > flute + 1e-9 {
        shank.push((flute, shank_d / 2.0));
    }
    let mut z = stickout;
    let mut widest = 0.0;
    for s in jv::arr(h.get("segments")) {
        let d0 = num_of(s, "d0");
        let d1 = num_of(s, "d1");
        let seg_h = num_of(s, "h");
        let n = if d1 > d0 { js::min(32.0, ((d1 - d0) / 2.0 / 0.1).ceil()) } else { 1.0 };
        let count = if n.is_finite() && n > 0.0 { n as usize } else { 0 };
        for k in 0..count {
            let kf = k as f64;
            let nf = n;
            let hh = z + (seg_h * kf) / nf;
            let r = js::max(d0, d0 + ((d1 - d0) * (kf + 1.0)) / nf) / 2.0;
            // `add(h, r)`: only a disc wider than every one below it matters
            if r > widest + 1e-9 {
                holder.push((hh, r));
                widest = r;
            }
        }
        z += seg_h;
    }
    let discs = |list: &[(f64, f64)]| -> Value {
        Value::Array(list.iter().map(|(h, r)| jv::obj(vec![("h", jv::num(*h)), ("r", jv::num(*r))])).collect())
    };
    jv::obj(vec![("shank", discs(&shank)), ("holder", discs(&holder))])
}

/// Outlines for drawing, `[[r, h]…]` from the axis and back to it: the cutter, the shank (or none), the holder (or none).
pub fn tool_outline(tool: &Value) -> Value {
    let r = num_of(tool, "d") / 2.0;
    let flute = num_of(tool, "fluteLen");
    let cyl = |r: f64, a: f64, b: f64| -> Value { Value::Array(vec![pair(0.0, a), pair(r, a), pair(r, b), pair(0.0, b)]) };
    let Some(h) = tool_holder(tool) else {
        let cut_to = js::max(flute, num_of(tool, "d"));
        return jv::obj(vec![("cut", cyl(r, 0.0, cut_to)), ("shank", Value::Null), ("holder", Value::Null)]);
    };
    let stickout = num_of(h, "stickout");
    let cut_to = js::min(flute, stickout);
    let mut outline = vec![pair(0.0, stickout)];
    let mut z = stickout;
    for s in jv::arr(h.get("segments")) {
        let d0 = num_of(s, "d0");
        let d1 = num_of(s, "d1");
        let seg_h = num_of(s, "h");
        outline.push(pair(d0 / 2.0, z));
        outline.push(pair(d1 / 2.0, z + seg_h));
        z += seg_h;
    }
    outline.push(pair(0.0, z));
    let shank = if stickout > flute {
        let sd = match h.get("shankD") {
            None | Some(Value::Null) => num_of(tool, "d"),
            Some(v) => jv::as_num(Some(v)).unwrap_or(f64::NAN),
        };
        cyl(sd / 2.0, flute, stickout)
    } else {
        Value::Null
    };
    jv::obj(vec![("cut", cyl(r, 0.0, cut_to)), ("shank", shank), ("holder", Value::Array(outline))])
}

// ---------------------------------------------------------------- the part: highest point within a radius

/// The highest z of triangle (a, b, c) inside the upright cylinder of radius r about (px, py); −∞ when they do not meet.
#[allow(clippy::too_many_arguments)]
pub fn tri_top_in_disc(ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, cx: f64, cy: f64, cz: f64, px: f64, py: f64, r: f64) -> f64 {
    let r2 = r * r;
    let mut top = f64::NEG_INFINITY;
    let vert = |top: &mut f64, x: f64, y: f64, z: f64| {
        if z > *top && (x - px) * (x - px) + (y - py) * (y - py) <= r2 {
            *top = z;
        }
    };
    vert(&mut top, ax, ay, az);
    vert(&mut top, bx, by, bz);
    vert(&mut top, cx, cy, cz);
    let edge = |top: &mut f64, x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64| {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let fx = x0 - px;
        let fy = y0 - py;
        let a = dx * dx + dy * dy;
        if a < 1e-18 {
            return;
        }
        let b = fx * dx + fy * dy;
        let disc = b * b - a * (fx * fx + fy * fy - r2);
        if disc < 0.0 {
            return;
        }
        let q = js::sqrt(disc);
        for u in [(-b - q) / a, (-b + q) / a] {
            if u >= 0.0 && u <= 1.0 {
                let z = z0 + (z1 - z0) * u;
                if z > *top {
                    *top = z;
                }
            }
        }
    };
    edge(&mut top, ax, ay, az, bx, by, bz);
    edge(&mut top, bx, by, bz, cx, cy, cz);
    edge(&mut top, cx, cy, cz, ax, ay, az);
    // inside the triangle: the highest point of the disc along the plane's slope, and the axis itself
    let den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
    if den.abs() < 1e-12 {
        return top;
    }
    let gx = ((by - cy) * (az - cz) + (cy - ay) * (bz - cz)) / den;
    let gy = ((cx - bx) * (az - cz) + (ax - cx) * (bz - cz)) / den;
    let g = js::hypot2(gx, gy);
    let candidates: Vec<(f64, f64)> = if g > 1e-12 { vec![(px + (r * gx) / g, py + (r * gy) / g), (px, py)] } else { vec![(px, py)] };
    for (x, y) in candidates {
        let l1 = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / den;
        let l2 = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / den;
        if l1 < -1e-12 || l2 < -1e-12 || 1.0 - l1 - l2 < -1e-12 {
            continue;
        }
        let z = cz + gx * (x - cx) + gy * (y - cy);
        if z > top {
            top = z;
        }
    }
    top
}

/// The mesh's triangles in square XY bins, each bin's list highest first (the JS WeakMap cache, as a field of
/// [`Part`]).
#[derive(Clone, Debug, Default)]
struct Bins {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    size: f64,
    nx: usize,
    ny: usize,
    top: Vec<f64>,
    down: Vec<bool>,
    lists: Vec<Vec<usize>>,
}

/// A part's mesh (`{positions, indices}`) with its triangle bins built once (cam-holder.js's `binsOf` cache).
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    bins: Bins,
}

fn vidx(indices: &[u32], k: usize) -> Option<usize> {
    indices.get(k).map(|x| *x as usize)
}
fn pat(positions: &[f64], idx: Option<usize>, off: usize) -> f64 {
    match idx {
        Some(i) => positions.get(i.saturating_mul(3).saturating_add(off)).copied().unwrap_or(f64::NAN),
        None => f64::NAN,
    }
}

fn bins_of(positions: &[f64], indices: &[u32]) -> Bins {
    let nt = indices.len() / 3;
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    let mut z0 = f64::INFINITY;
    let mut i = 0usize;
    while i < positions.len() {
        let px = positions.get(i).copied().unwrap_or(f64::NAN);
        let py = positions.get(i + 1).copied().unwrap_or(f64::NAN);
        let pz = positions.get(i + 2).copied().unwrap_or(f64::NAN);
        x0 = js::min(x0, px);
        x1 = js::max(x1, px);
        y0 = js::min(y0, py);
        y1 = js::max(y1, py);
        z0 = js::min(z0, pz);
        i += 3;
    }
    if nt == 0 {
        x0 = 0.0;
        y0 = 0.0;
        x1 = 0.0;
        y1 = 0.0;
        z0 = 0.0;
    }
    let size = js::max(1.0, js::max(x1 - x0, y1 - y0) / 128.0);
    let nxf = js::max(1.0, ((x1 - x0) / size).ceil());
    let nyf = js::max(1.0, ((y1 - y0) / size).ceil());
    let nx = if nxf.is_finite() && nxf > 0.0 { nxf as usize } else { 0 };
    let ny = if nyf.is_finite() && nyf > 0.0 { nyf as usize } else { 0 };
    let mut top = vec![0.0; nt];
    let mut down = vec![false; nt];
    let total = nx.saturating_mul(ny);
    let mut lists: Vec<Vec<usize>> = vec![Vec::new(); total];
    let cell = |v: f64, n: usize| -> Option<usize> {
        if n == 0 {
            return None;
        }
        let c = js::min((n as f64) - 1.0, js::max(0.0, (v / size).floor()));
        if c.is_finite() && c >= 0.0 { Some(c as usize) } else { None }
    };
    for k in 0..nt {
        let ia = vidx(indices, k * 3);
        let iq = vidx(indices, k * 3 + 1);
        let ic = vidx(indices, k * 3 + 2);
        let ax = pat(positions, ia, 0);
        let ay = pat(positions, ia, 1);
        let az = pat(positions, ia, 2);
        let bx = pat(positions, iq, 0);
        let by = pat(positions, iq, 1);
        let bz = pat(positions, iq, 2);
        let cx = pat(positions, ic, 0);
        let cy = pat(positions, ic, 1);
        let cz = pat(positions, ic, 2);
        top[k] = js::max_of([az, bz, cz]);
        let ux = bx - ax;
        let uy = by - ay;
        let uz = bz - az;
        let vx = cx - ax;
        let vy = cy - ay;
        let vz = cz - az;
        let n3 = ux * vy - uy * vx;
        // faces that look down and are not the part's underside: material with room under it
        down[k] = n3 < -0.2 * js::hypot3(uy * vz - uz * vy, uz * vx - ux * vz, n3) && js::min_of([az, bz, cz]) > z0 + 0.01;
        let (Some(i0), Some(i1)) = (cell(js::min_of([ax, bx, cx]) - x0, nx), cell(js::max_of([ax, bx, cx]) - x0, nx)) else {
            continue;
        };
        let (Some(j0), Some(j1)) = (cell(js::min_of([ay, by, cy]) - y0, ny), cell(js::max_of([ay, by, cy]) - y0, ny)) else {
            continue;
        };
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(l) = lists.get_mut(j.saturating_mul(nx).saturating_add(i)) {
                    l.push(k);
                }
            }
        }
    }
    for l in &mut lists {
        l.sort_by(|a, b| top[*b].total_cmp(&top[*a]));
    }
    Bins { x0, y0, x1, y1, size, nx, ny, top, down, lists }
}

impl Part {
    pub fn new(positions: Vec<f64>, indices: Vec<u32>) -> Self {
        let bins = bins_of(&positions, &indices);
        Part { positions, indices, bins }
    }
    /// `{positions, indices}` from a JSON value (missing entries ignored, as the JS's typed arrays hold numbers).
    pub fn from_value(v: &Value) -> Self {
        let positions: Vec<f64> = jv::arr(v.get("positions")).iter().filter_map(|x| jv::as_num(Some(x))).collect();
        let indices: Vec<u32> = jv::arr(v.get("indices")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as u32).collect();
        Part::new(positions, indices)
    }

    /// The highest point of the part within r of (px, py), looked for only above `floor` (returns `floor` when there is
    /// none higher). `down_only`: of the faces that look down.
    pub fn part_top(&self, px: f64, py: f64, r: f64, floor: f64, down_only: bool) -> f64 {
        let b = &self.bins;
        let mut best = floor;
        if !(r > 0.0) || px + r < b.x0 || px - r > b.x1 || py + r < b.y0 || py - r > b.y1 {
            return best;
        }
        if b.nx == 0 || b.ny == 0 {
            return best;
        }
        let i0f = js::max(0.0, ((px - r - b.x0) / b.size).floor());
        let i1f = js::min((b.nx as f64) - 1.0, ((px + r - b.x0) / b.size).floor());
        let j0f = js::max(0.0, ((py - r - b.y0) / b.size).floor());
        let j1f = js::min((b.ny as f64) - 1.0, ((py + r - b.y0) / b.size).floor());
        if !(i1f >= i0f) || !(j1f >= j0f) {
            return best;
        }
        let (i0, i1) = (i0f as usize, i1f as usize);
        let (j0, j1) = (j0f as usize, j1f as usize);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let list = match b.lists.get(j.saturating_mul(b.nx).saturating_add(i)) {
                    Some(l) => l,
                    None => continue,
                };
                for &k in list {
                    let topk = b.top.get(k).copied().unwrap_or(f64::NEG_INFINITY);
                    if topk <= best {
                        break;
                    }
                    if down_only && !b.down.get(k).copied().unwrap_or(false) {
                        continue;
                    }
                    if k * 3 + 2 >= self.indices.len() {
                        continue;
                    }
                    let ia = vidx(&self.indices, k * 3);
                    let iq = vidx(&self.indices, k * 3 + 1);
                    let ic = vidx(&self.indices, k * 3 + 2);
                    let z = tri_top_in_disc(
                        pat(&self.positions, ia, 0),
                        pat(&self.positions, ia, 1),
                        pat(&self.positions, ia, 2),
                        pat(&self.positions, iq, 0),
                        pat(&self.positions, iq, 1),
                        pat(&self.positions, iq, 2),
                        pat(&self.positions, ic, 0),
                        pat(&self.positions, ic, 1),
                        pat(&self.positions, ic, 2),
                        px,
                        py,
                        r,
                    );
                    if z > best {
                        best = z;
                    }
                }
            }
        }
        best
    }
}

/// `partTop(mesh, px, py, r, floor, downOnly)`.
pub fn part_top(mesh: &Part, px: f64, py: f64, r: f64, floor: f64, down_only: bool) -> f64 {
    mesh.part_top(px, py, r, floor, down_only)
}

// ---------------------------------------------------------------- the stock left: the simulation's height map

#[derive(Clone, Debug, Default)]
struct StockCache {
    nx: usize,
    ny: usize,
    max: Vec<f64>,
}

/// The stock simulation's height map (`cam-sim.js` `Sim`): a grid of leftover heights, with the JS block cache.
pub struct StockSim {
    pub nx: usize,
    pub ny: usize,
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub z: Vec<f64>,
    cache: RefCell<Option<StockCache>>,
}

impl std::fmt::Debug for StockSim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StockSim")
            .field("nx", &self.nx)
            .field("ny", &self.ny)
            .field("x0", &self.x0)
            .field("y0", &self.y0)
            .field("cell", &self.cell)
            .field("z", &self.z.len())
            .finish()
    }
}

impl StockSim {
    pub fn new(nx: usize, ny: usize, x0: f64, y0: f64, cell: f64, z: Vec<f64>) -> Self {
        StockSim { nx, ny, x0, y0, cell, z, cache: RefCell::new(None) }
    }
    pub fn from_value(v: &Value) -> Self {
        let dim = |k: &str| jv::as_num(v.get(k)).map(|x| x as usize).unwrap_or(0);
        StockSim {
            nx: dim("nx"),
            ny: dim("ny"),
            x0: num_of(v, "x0"),
            y0: num_of(v, "y0"),
            cell: num_of(v, "cell"),
            z: jv::arr(v.get("z")).iter().filter_map(|x| jv::as_num(Some(x))).collect(),
            cache: RefCell::new(None),
        }
    }
}

fn block_top(sim: &StockSim, cache: &mut StockCache, bi: usize, bj: usize) -> f64 {
    let mut m = f64::NEG_INFINITY;
    let j1 = js::min(sim.ny as f64, ((bj + 1) * BLOCK) as f64) as usize;
    let i1 = js::min(sim.nx as f64, ((bi + 1) * BLOCK) as f64) as usize;
    for j in (bj * BLOCK)..j1 {
        for i in (bi * BLOCK)..i1 {
            let z = sim.z.get(j.saturating_mul(sim.nx).saturating_add(i)).copied().unwrap_or(f64::NAN);
            m = js::max(m, z);
        }
    }
    if let Some(slot) = cache.max.get_mut(bj.saturating_mul(cache.nx).saturating_add(bi)) {
        *slot = m;
    }
    m
}

/// The highest stock left in the cells whose centre is within r of (px, py), above `floor`. The stock only ever goes
/// down, so a block's remembered height is an upper bound and is worked out again only when it could matter.
pub fn stock_top(sim: &StockSim, px: f64, py: f64, r: f64, floor: f64) -> f64 {
    let mut best = floor;
    if !(r > 0.0) {
        return best;
    }
    let c = sim.cell;
    let r2 = r * r;
    let i0f = js::max(0.0, ((px - r - sim.x0) / c - 0.5).ceil());
    let i1f = js::min((sim.nx as f64) - 1.0, ((px + r - sim.x0) / c - 0.5).floor());
    let j0f = js::max(0.0, ((py - r - sim.y0) / c - 0.5).ceil());
    let j1f = js::min((sim.ny as f64) - 1.0, ((py + r - sim.y0) / c - 0.5).floor());
    if !(i1f >= i0f) || !(j1f >= j0f) {
        return best;
    }
    let (i0, i1) = (i0f as usize, i1f as usize);
    let (j0, j1) = (j0f as usize, j1f as usize);
    let mut guard = sim.cache.borrow_mut();
    if guard.is_none() {
        let nx = ((sim.nx as f64) / (BLOCK as f64)).ceil();
        let ny = ((sim.ny as f64) / (BLOCK as f64)).ceil();
        let nx = if nx.is_finite() && nx > 0.0 { nx as usize } else { 0 };
        let ny = if ny.is_finite() && ny > 0.0 { ny as usize } else { 0 };
        *guard = Some(StockCache { nx, ny, max: vec![f64::INFINITY; nx.saturating_mul(ny)] });
    }
    let Some(cache) = guard.as_mut() else { return best };
    if cache.nx == 0 || cache.ny == 0 {
        return best;
    }
    for bj in (j0 / BLOCK)..=(j1 / BLOCK) {
        for bi in (i0 / BLOCK)..=(i1 / BLOCK) {
            let idx = bj.saturating_mul(cache.nx).saturating_add(bi);
            if cache.max.get(idx).copied().unwrap_or(f64::INFINITY) <= best {
                continue;
            }
            let a = std::cmp::max(i0, bi * BLOCK);
            let b = std::cmp::min(i1, bi * BLOCK + BLOCK - 1);
            let d = std::cmp::max(j0, bj * BLOCK);
            let e = std::cmp::min(j1, bj * BLOCK + BLOCK - 1);
            // the whole block's height first: when it cannot beat the best so far, no cell in it can
            if block_top(sim, cache, bi, bj) <= best {
                continue;
            }
            for j in d..=e {
                let dy = sim.y0 + ((j as f64) + 0.5) * c - py;
                for i in a..=b {
                    let z = sim.z.get(j.saturating_mul(sim.nx).saturating_add(i)).copied().unwrap_or(f64::NAN);
                    if z <= best {
                        continue;
                    }
                    let dx = sim.x0 + ((i as f64) + 0.5) * c - px;
                    if dx * dx + dy * dy <= r2 {
                        best = z;
                    }
                }
            }
        }
    }
    best
}

// ---------------------------------------------------------------- the check of one operation

/// The other copies of the part seen from each copy: the offsets at which the part has to be looked at (the program at
/// more places).
pub fn place_offsets(places: Option<&Value>) -> Vec<[f64; 2]> {
    let mut seen: Vec<(String, [f64; 2])> = vec![("0,0".to_string(), [0.0, 0.0])];
    let Some(places) = places.filter(|p| jv::truthy(Some(p))) else {
        return vec![[0.0, 0.0]];
    };
    let on: Vec<&Value> = jv::arr(Some(places)).iter().filter(|p| jv::truthy(p.get("on"))).collect();
    for a in &on {
        let ax = num_of(a, "x");
        let ay = num_of(a, "y");
        for b in &on {
            let d = [num_of(b, "x") - ax, num_of(b, "y") - ay];
            let key = format!("{},{}", js::to_fixed(d[0], 3), js::to_fixed(d[1], 3));
            if !seen.iter().any(|(k, _)| *k == key) && seen.len() < 400 {
                seen.push((key, d));
            }
        }
    }
    seen.into_iter().map(|(_, d)| d).collect()
}

fn length_of(s: &Value) -> f64 {
    let a = pt3(s.get("a"));
    let b = pt3(s.get("b"));
    if s.get("k").and_then(Value::as_str) != Some("arc") {
        return js::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    }
    let c = pt3(s.get("c"));
    let sw = num_of(s, "sw");
    js::hypot2(sw.abs() * js::hypot2(a[0] - c[0], a[1] - c[1]), b[2] - a[2])
}

fn point_at(s: &Value, u: f64) -> [f64; 3] {
    let a = pt3(s.get("a"));
    let b = pt3(s.get("b"));
    if s.get("k").and_then(Value::as_str) != Some("arc") {
        return [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
    }
    let c = pt3(s.get("c"));
    let sw = num_of(s, "sw");
    let r = js::hypot2(a[0] - c[0], a[1] - c[1]);
    let an = js::atan2(a[1] - c[1], a[0] - c[0]) + sw * u;
    [c[0] + r * js::cos(an), c[1] + r * js::sin(an), a[2] + (b[2] - a[2]) * u]
}

/// The machine model the holder check looks at: the part mesh, its box (for the chord-deviation margin) and the
/// program places (cam.js `machineModel`).
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub mesh: Part,
    pub box_min: Option<[f64; 3]>,
    pub box_max: Option<[f64; 3]>,
    pub places: Option<Value>,
}

impl Model {
    pub fn new(mesh: Part) -> Self {
        Model { mesh, box_min: None, box_max: None, places: None }
    }
    fn size(&self) -> f64 {
        match (self.box_min, self.box_max) {
            (Some(mn), Some(mx)) => js::hypot3(mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]),
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Disc {
    h: f64,
    r: f64,
}
fn discs_of(v: &Value) -> Vec<Disc> {
    jv::arr(v.get("holder")).iter().map(|d| Disc { h: num_of(d, "h"), r: num_of(d, "r") }).collect()
}
fn discs_of_shank(v: &Value) -> Vec<Disc> {
    jv::arr(v.get("shank")).iter().map(|d| Disc { h: num_of(d, "h"), r: num_of(d, "r") }).collect()
}

/// The check of one operation's moves (`cam-paths.js` passes its `segments`). Call [`Check::step`] for each segment in
/// order, after the simulation has swept it; then [`Check::done`].
pub struct Check<'a> {
    model: &'a Model,
    sim: Option<&'a StockSim>,
    shank: Vec<Disc>,
    holder: Vec<Disc>,
    side: f64,
    offsets: Vec<[f64; 2]>,
    step: f64,
    d: f64,
    flute_len: f64,
    stickout: f64,
    need: f64,
    at: Option<[f64; 3]>,
    depth: f64,
    against: Option<&'static str>,
    shank_need: f64,
    shank_at: Option<[f64; 3]>,
    shank_depth: f64,
    undercut: bool,
    red: Vec<f64>,
    hits: Vec<[f64; 3]>,
    capped: Option<f64>,
    samples: u64,
}

/// `Material above (z + d.h) within d.r of (x, y)`: how far in, looked for beyond `best`.
/// → [need, against, height above the tip].
fn over(
    model: &Model,
    sim: Option<&StockSim>,
    side: f64,
    offsets: &[[f64; 2]],
    discs: &[Disc],
    x: f64,
    y: f64,
    z: f64,
    best: f64,
) -> (f64, Option<&'static str>, f64) {
    let mut need = best;
    let mut against: Option<&'static str> = None;
    let mut depth = 0.0;
    for d in discs {
        let floor = z + d.h + need;
        let mut top = floor;
        for o in offsets {
            top = model.mesh.part_top(x - o[0], y - o[1], d.r - side, top, false);
        }
        if top > floor {
            need = top - z - d.h;
            against = Some("part");
            depth = top - z;
        }
        if let Some(sm) = sim {
            let f = z + d.h + need;
            let s = stock_top(sm, x, y, d.r - js::max(side, 0.71 * sm.cell), f);
            if s > f {
                need = s - z - d.h;
                against = Some("stock");
                depth = s - z;
            }
        }
    }
    (need, against, depth)
}

/// `createCheck({ tool, model, sim, segs, cap })`.
pub fn create_check<'a>(tool: &Value, model: &'a Model, sim: Option<&'a StockSim>, segs: &[Value], cap: Option<f64>) -> Check<'a> {
    let discs = holder_discs(tool);
    let shank = discs_of_shank(&discs);
    let holder = discs_of(&discs);
    let size = model.size();
    let side = 2e-4 * size + 0.01; // the display mesh's chord deviation: a wall the flute touches is not a hit
    let offsets = place_offsets(model.places.as_ref());
    let total = segs.iter().fold(0.0, |n, s| n + length_of(s));
    let d = num_of(tool, "d");
    let fine = js::min(1.0, js::max(0.25, d / 6.0));
    // each move is sampled at both ends, so the moves themselves count against the cap too
    let cap = cap.unwrap_or(SAMPLE_CAP as f64);
    let step = js::max(fine, total / js::max(1.0, cap - segs.len() as f64));
    let capped = if step > fine + 1e-9 { Some(step) } else { None };
    let stickout = tool.get("holder").and_then(|h| h.get("stickout")).and_then(|v| jv::as_num(Some(v))).unwrap_or(f64::NAN);
    Check {
        model,
        sim,
        shank,
        holder,
        side,
        offsets,
        step,
        d,
        flute_len: num_of(tool, "fluteLen"),
        stickout,
        need: 0.0,
        at: None,
        depth: 0.0,
        against: None,
        shank_need: 0.0,
        shank_at: None,
        shank_depth: 0.0,
        undercut: false,
        red: Vec::new(),
        hits: Vec::new(),
        capped,
        samples: 0,
    }
}

impl Check<'_> {
    fn sample(&mut self, p: [f64; 3]) -> bool {
        let [x, y, z] = p;
        self.samples += 1;
        let mut hit = false;
        let (hn, ha, hd) = over(self.model, self.sim, self.side, &self.offsets, &self.holder, x, y, z, TOL_Z);
        if let Some(a) = ha {
            hit = true;
            if hn > self.need {
                self.need = hn;
                self.at = Some(p);
                self.against = Some(a);
                self.depth = hd;
            }
        }
        if !self.shank.is_empty() {
            let (sn, sa, sd) = over(self.model, self.sim, self.side, &self.offsets, &self.shank, x, y, z, TOL_Z);
            if let Some(a) = sa {
                hit = true;
                if sn > self.shank_need {
                    self.shank_need = sn;
                    self.shank_at = Some(p);
                    self.shank_depth = sd;
                    let _ = a;
                }
            }
        }
        if !self.undercut {
            for o in &self.offsets {
                if self.model.mesh.part_top(x - o[0], y - o[1], self.d / 2.0 - self.side, z + TOL_Z, true) > z + TOL_Z {
                    self.undercut = true;
                    break;
                }
            }
        }
        hit
    }

    /// Check one segment (after the simulation has swept it).
    pub fn step(&mut self, s: &Value) {
        let n = js::max(1.0, (length_of(s) / self.step).ceil());
        if n.is_nan() {
            return;
        }
        let n_usize = if n.is_finite() { n as usize } else { 0 };
        let mut prev: Option<[f64; 3]> = None;
        let mut prev_hit = false;
        for i in 0..=n_usize {
            let i_f = i as f64;
            let p = point_at(s, i_f / n);
            let hit = self.sample(p);
            if hit && self.red.len() < RED_CAP * 6 {
                // the piece of the move up to here (or a short mark when only one sample hits)
                let q = match prev {
                    Some(pv) if prev_hit || i > 0 => pv,
                    _ => point_at(s, js::min(1.0, (i_f + 1.0) / n)),
                };
                self.red.extend_from_slice(&[q[0], q[1], q[2], p[0], p[1], p[2]]);
            }
            prev = Some(p);
            prev_hit = hit;
        }
        // the moves that END in a hit: there the drawn holder (at the move's end) is shown red
        if prev_hit && self.hits.len() < RED_CAP {
            self.hits.push(pt3(s.get("b")));
        }
    }

    /// The operation's holder result (`status: hit|shank|unchecked|clear`, the need and its point, the shank, red
    /// marks, hits, samples, the cap).
    pub fn done(&self) -> Value {
        let stickout = self.stickout;
        let clears = ((stickout + self.need) * 10.0 - 1e-6).ceil() / 10.0;
        let status = if self.need > 0.0 {
            "hit"
        } else if self.shank_need > 0.0 {
            "shank"
        } else if self.undercut {
            "unchecked"
        } else {
            "clear"
        };
        let mut out: Vec<(&str, Value)> = vec![("status", status.into())];
        if self.need > 0.0 {
            out.push(("at", self.at.map_or(Value::Null, spt)));
            out.push(("depth", jv::num(self.depth)));
            out.push(("stickout", jv::num(stickout)));
            out.push(("clears", jv::num(clears)));
            out.push(("against", self.against.map_or(Value::Null, |a| a.into())));
        }
        if self.shank_need > 0.0 {
            out.push((
                "shank",
                jv::obj(vec![
                    ("at", self.shank_at.map_or(Value::Null, spt)),
                    ("depth", jv::num(self.shank_depth)),
                    ("from", jv::num(self.flute_len)),
                ]),
            ));
        }
        out.push(("undercut", Value::Bool(self.undercut)));
        if let Some(c) = self.capped {
            out.push(("capped", jv::num(c)));
        }
        out.push(("red", jv::nums(&self.red)));
        out.push(("hits", Value::Array(self.hits.iter().map(|h| spt(*h)).collect())));
        out.push(("samples", jv::num(self.samples as f64)));
        jv::obj(out)
    }
}

/// The sentences for an operation's warning list (lengths in millimeters; the panel shows them in the part's unit).
pub fn holder_warnings(r: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let f = |v: f64| js::fmt_fixed(v, 2);
    if r.get("status").and_then(Value::as_str) == Some("hit") {
        let against = if r.get("against").and_then(Value::as_str) == Some("stock") {
            t("mfg.holder.against_stock", &[])
        } else {
            t("mfg.holder.against_part", &[])
        };
        let at = pt3(r.get("at"));
        let vars: [(&str, F); 7] = [
            ("against", F::S(against)),
            ("x", F::S(f(at[0]))),
            ("y", F::S(f(at[1]))),
            ("z", F::S(f(at[2]))),
            ("depth", F::S(f(num_of(r, "depth")))),
            ("stickout", F::S(f(num_of(r, "stickout")))),
            ("clears", F::S(f(num_of(r, "clears")))),
        ];
        let clears = num_of(r, "clears");
        let key = if clears <= HOLDER_LIMITS.2 { "mfg.holder.warn" } else { "mfg.holder.warn_never" };
        out.push(t(key, &vars));
    }
    if let Some(sh) = r.get("shank").filter(|v| jv::truthy(Some(v))) {
        let at = pt3(sh.get("at"));
        out.push(t(
            "mfg.holder.warn_shank",
            &[
                ("x", F::S(f(at[0]))),
                ("y", F::S(f(at[1]))),
                ("z", F::S(f(at[2]))),
                ("depth", F::S(f(num_of(sh, "depth")))),
                ("from", F::S(f(num_of(sh, "from")))),
            ],
        ));
    }
    if jv::truthy(r.get("undercut")) {
        out.push(t("mfg.holder.warn_undercut", &[]));
    }
    if let Some(c) = r.get("capped").filter(|c| jv::truthy(Some(c))) {
        let step = jv::as_num(Some(c)).unwrap_or(f64::NAN);
        out.push(t("mfg.holder.warn_capped", &[("step", F::S(f(step)))]));
    }
    out
}

// ---------------------------------------------------------------- a holder profile read off a part

#[derive(Clone, Debug)]
struct Piece {
    z0: f64,
    z1: f64,
    r0: f64,
    r1: f64,
    pts: Vec<(f64, f64)>,
    lift: f64,
    added: f64,
}

fn join(a: &Piece, b: &Piece) -> Piece {
    let z0 = a.z0;
    let z1 = b.z1;
    let mut pts = a.pts.clone();
    pts.extend_from_slice(&b.pts);
    let slope = (b.r1 - a.r0) / (z1 - z0);
    let mut lift = 0.0f64;
    for (z, r) in &pts {
        lift = js::max(lift, r - (a.r0 + slope * (z - z0)));
    }
    let r0 = a.r0 + lift;
    let r1 = b.r1 + lift;
    let area = |q: &Piece| ((q.r0 + q.r1) / 2.0) * (q.z1 - q.z0);
    Piece { z0, z1, r0, r1, pts, lift, added: ((r0 + r1) / 2.0) * (z1 - z0) - area(a) - area(b) }
}

/// The profile of a part about an upright axis through (cx, cy): the largest radius at every height, as at most 8
/// cylinders and cones from the lowest point up. `mesh` is in the frame whose Z is the axis (the machine model's).
/// Where pieces have to be joined the result is never smaller than the part.
pub fn profile_from_mesh(mesh: &Part, cx: f64, cy: f64) -> Result<Value, String> {
    let p = &mesh.positions;
    let idx = &mesh.indices;
    if idx.is_empty() {
        return Err(t("mfg.holder.err.no_part", &[]));
    }
    let key = |z: f64| js::round(z * 1e3) as i64;
    // Map key -> first z seen, then the values sorted ascending
    let mut at: HashMap<i64, f64> = HashMap::new();
    let mut i = 0usize;
    while i < p.len() {
        let z = p.get(i + 2).copied().unwrap_or(f64::NAN);
        at.entry(key(z)).or_insert(z);
        i += 3;
    }
    let mut zs: Vec<f64> = at.values().copied().collect();
    zs.sort_by(|a, b| a.total_cmp(b));
    if zs.len() < 2 || !(zs[zs.len() - 1] - zs[0] <= HOLDER_LIMITS.1 * 1.000001) {
        return Err(t("mfg.holder.err.height", &[("max", F::N(HOLDER_LIMITS.1))]));
    }
    let index: HashMap<i64, usize> = zs.iter().enumerate().map(|(i, z)| (key(*z), i)).collect();
    let mut lo = vec![0.0f64; zs.len() - 1];
    let mut hi = vec![0.0f64; zs.len() - 1];
    let mut work = 0i64;
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut k = 0usize;
    while k + 2 < idx.len() {
        for e in 0..3 {
            let mut a = idx[k + e] as usize;
            let mut b = idx[k + (e + 1) % 3] as usize;
            let za0 = pat(p, Some(a), 2);
            let zb0 = pat(p, Some(b), 2);
            if za0 > zb0 {
                std::mem::swap(&mut a, &mut b);
            }
            let id = (a, b);
            if !seen.insert(id) {
                continue;
            }
            let za = pat(p, Some(a), 2);
            let zb = pat(p, Some(b), 2);
            let (Some(&i0), Some(&i1)) = (index.get(&key(za)), index.get(&key(zb))) else {
                continue;
            };
            if i0 == i1 {
                continue;
            }
            work += (i1 - i0) as i64;
            if work > 5_000_000 {
                return Err(t("mfg.holder.err.complex", &[]));
            }
            let ax = pat(p, Some(a), 0);
            let ay = pat(p, Some(a), 1);
            let bx = pat(p, Some(b), 0);
            let by = pat(p, Some(b), 1);
            let r_at = |z: f64| -> f64 {
                let u = (z - za) / (zb - za);
                js::hypot2(ax + (bx - ax) * u - cx, ay + (by - ay) * u - cy)
            };
            for i in i0..i1 {
                lo[i] = js::max(lo[i], r_at(zs[i]));
                hi[i] = js::max(hi[i], r_at(zs[i + 1]));
            }
        }
        k += 3;
    }
    // pieces [z0, z1, r0, r1, pts]; two neighbours join under the line through their ends, lifted until no point stands out
    let mut parts: Vec<Piece> = Vec::new();
    for i in 0..lo.len() {
        let mut pnew =
            Piece { z0: zs[i], z1: zs[i + 1], r0: lo[i], r1: hi[i], pts: vec![(zs[i], lo[i]), (zs[i + 1], hi[i])], lift: 0.0, added: 0.0 };
        // join at once what lies on one line (within a micrometer)
        while let Some(last) = parts.last() {
            let q = join(last, &pnew);
            let straight = q.lift < 1e-3 && q.pts.iter().all(|(z, r)| q.r0 + ((q.r1 - q.r0) * (z - q.z0)) / (q.z1 - q.z0) - r < 2e-3);
            if !straight || (last.r1 - pnew.r0).abs() > 2e-3 {
                break;
            }
            parts.pop();
            pnew = q;
        }
        parts.push(pnew);
    }
    if parts.len() > 2000 {
        return Err(t("mfg.holder.err.complex", &[]));
    }
    while parts.len() > HOLDER_SEGMENTS {
        let mut best = 0usize;
        let mut joined: Option<Piece> = None;
        for i in 0..parts.len().saturating_sub(1) {
            let q = join(&parts[i], &parts[i + 1]);
            let better = match &joined {
                None => true,
                Some(j) => q.added < j.added,
            };
            if better {
                joined = Some(q);
                best = i;
            }
        }
        let Some(j) = joined else { break };
        parts.splice(best..=best + 1, std::iter::once(j));
    }
    let dia = |r: f64| js::fixed_num(2.0 * r, 3);
    let mut segments = Vec::with_capacity(parts.len());
    for p in &parts {
        let d0 = dia(p.r0);
        let d1 = dia(p.r1);
        let h = js::max(0.001, js::fixed_num(p.z1 - p.z0, 3));
        segments.push(jv::obj(vec![("d0", jv::num(d0)), ("d1", jv::num(d1)), ("h", jv::num(h))]));
    }
    let wide = segments.iter().any(|s| js::max(num_of(s, "d0"), num_of(s, "d1")) > HOLDER_LIMITS.0);
    if wide {
        return Err(t("mfg.holder.err.wide", &[("max", F::N(HOLDER_LIMITS.0))]));
    }
    Ok(Value::Array(segments))
}

/// The same profile the other end down.
pub fn flip_segments(segments: &Value) -> Value {
    Value::Array(
        jv::arr(Some(segments))
            .iter()
            .rev()
            .map(|s| jv::obj(vec![("d0", jv::num(num_of(s, "d1"))), ("d1", jv::num(num_of(s, "d0"))), ("h", jv::num(num_of(s, "h")))]))
            .collect(),
    )
}

// ---------------------------------------------------------------- named holders kept in the browser

/// The named holders in the storage (`localStorage`): at most 200 valid, named ones; a damaged store reads empty.
pub fn saved_holders(storage: Option<&dyn Storage>) -> Vec<Value> {
    let Some(st) = storage else { return Vec::new() };
    let Some(raw) = st.get(HOLDERS_KEY) else { return Vec::new() };
    if raw.is_empty() || js::len16(&raw) > HOLDERS_BYTES {
        return Vec::new();
    }
    let Some(list) = jv::parse(&raw) else { return Vec::new() };
    if !list.is_array() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for h in jv::arr(Some(&list)).iter().take(HOLDERS_MAX) {
        if let Ok(r) = read_holder(Some(h))
            && jv::truthy(r.get("name"))
        {
            out.push(r);
        }
    }
    out
}

/// Keep a named holder; one of the same name is replaced. → true when the browser kept it.
pub fn save_holder(holder: &Value, storage: Option<&dyn Storage>) -> Result<bool, String> {
    let Some(st) = storage else { return Ok(false) };
    if !jv::truthy(holder.get("name")) {
        return Ok(false);
    }
    let name = holder.get("name");
    let mut list: Vec<Value> = saved_holders(Some(st)).into_iter().filter(|h| !jv::strict_eq(h.get("name"), name)).collect();
    if list.len() >= HOLDERS_MAX {
        return Ok(false);
    }
    list.push(read_holder(Some(holder))?);
    let text = jv::stringify(&Value::Array(list));
    Ok(st.set(HOLDERS_KEY, &text))
}

/// The named holders on offer: the part's tools' first, then the browser's saved ones (one per name).
pub fn named_holders(tools: &[Value], storage: Option<&dyn Storage>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut push = |out: &mut Vec<Value>, seen: &mut Vec<String>, h: Value| {
        let name = jv::s(&h, "name").to_string();
        if !seen.contains(&name) {
            seen.push(name);
            out.push(h);
        }
    };
    for tool in tools {
        if let Some(h) = tool.get("holder").filter(|h| jv::truthy(Some(h)) && jv::truthy(h.get("name"))) {
            push(&mut out, &mut seen, h.clone());
        }
    }
    for h in saved_holders(storage) {
        push(&mut out, &mut seen, h);
    }
    out
}
