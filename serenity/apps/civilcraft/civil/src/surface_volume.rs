//! surface-volume.js — volume between two surfaces (MW.284): cut, fill and net between ANY two surfaces, by triangle
//! prisms (exact) or a grid of cells, kept as a volume surface. The numbers are this file; the panel is
//! `surface-volume-ui.js` (not ported). No DOM, no strings beyond the catalog words of the CSV.
//!
//! Words: the BASE surface is what is there, the COMPARISON surface is what it is compared with. d = comparison − base
//! at a place: d > 0 is FILL, d < 0 is CUT. net = fill − cut. Lengths are project units, volumes units cubed.

use crate::geo::P2;
use crate::i18n::t;
use crate::js::{arr, fin, jnum, log10, num_to_string, pow, slice16, strip_controls, to_fixed, to_js_string, trim, truthy};
use crate::re;
use crate::tin::{Bounds, Surface};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const MAX_PIECES: usize = 400_000;
pub const MAX_VOL: usize = 40;

/// The row labels of the CSV, by key (English; the panel passes its own words from the language system).
pub const CSV_WORDS: [(&str, &str); 23] = [
    ("item", "Item"),
    ("value", "Value"),
    ("unit", "Unit"),
    ("title", "Title"),
    ("base", "Base surface"),
    ("comp", "Comparison surface"),
    ("outline", "Outline"),
    ("method", "Method"),
    ("cell", "Cell size"),
    ("cells", "Cells"),
    ("cut", "Cut"),
    ("fill", "Fill"),
    ("net", "Net (fill minus cut)"),
    ("cutArea", "Cut area"),
    ("fillArea", "Fill area"),
    ("maxCut", "Largest depth of cut"),
    ("maxFill", "Largest height of fill"),
    ("shrink", "Shrink"),
    ("swell", "Swell"),
    ("usable", "Usable cut after shrink"),
    ("netAfterShrink", "Net after shrink (usable cut minus fill)"),
    ("loose", "Loose cut after swell"),
    ("date", "Worked out"),
];

/// The CSV words as the 0.14.0 catalog has them (same text as [`CSV_WORDS`] in English).
pub fn csv_words() -> Map<String, Value> {
    let mut m = Map::new();
    for (k, _) in CSV_WORDS {
        m.insert(k.to_string(), Value::String(t(&format!("sv.csv.{k}"), &[])));
    }
    m
}

/// Neumaier's compensated sum: a volume of millions of small prisms keeps its digits.
struct Sum {
    s: f64,
    c: f64,
}
impl Sum {
    fn new() -> Self {
        Sum { s: 0.0, c: 0.0 }
    }
    fn add(&mut self, x: f64) {
        let t = self.s + x;
        self.c += if self.s.abs() >= x.abs() { (self.s - t) + x } else { (x - t) + self.s };
        self.s = t;
    }
    fn v(&self) -> f64 {
        self.s + self.c
    }
}

// ---------------------------------------------------------------------------------------------------------------- triangles

/// A Surface → project coordinates, the triangles and the bounds (`meshOf`).
pub struct Mesh<'a> {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: &'a [f64],
    pub tris: &'a [u32],
    pub n_t: usize,
    pub bounds: Bounds,
}

/// `meshOf(s)`.
pub fn mesh_of(s: &Surface) -> Mesh<'_> {
    let n = s.x.len();
    let mut x = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    for i in 0..n {
        x.push(s.x.g(i) + s.ox);
        y.push(s.y.g(i) + s.oy);
    }
    Mesh { x, y, z: s.z.as_vec().as_slice(), tris: s.tris.as_vec().as_slice(), n_t: s.n_t, bounds: s.bounds() }
}

fn gv(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(f64::NAN)
}

/// The plane z = z0 + gx·x + gy·y of triangle t in coordinates moved by (cx, cy); None when it stands on its edge.
fn plane_of(m: &Mesh<'_>, t: usize, cx: f64, cy: f64) -> Option<Plane> {
    let a = m.tris.get(3 * t).copied().unwrap_or(0) as usize;
    let b = m.tris.get(3 * t + 1).copied().unwrap_or(0) as usize;
    let c = m.tris.get(3 * t + 2).copied().unwrap_or(0) as usize;
    let x0 = gv(&m.x, a) - cx;
    let y0 = gv(&m.y, a) - cy;
    let x1 = gv(&m.x, b) - cx;
    let y1 = gv(&m.y, b) - cy;
    let x2 = gv(&m.x, c) - cx;
    let y2 = gv(&m.y, c) - cy;
    let det = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
    if !(det.abs() > 1e-12) {
        return None;
    }
    let dz1 = gv(m.z, b) - gv(m.z, a);
    let dz2 = gv(m.z, c) - gv(m.z, a);
    let gx = (dz1 * (y2 - y0) - dz2 * (y1 - y0)) / det;
    let gy = (dz2 * (x1 - x0) - dz1 * (x2 - x0)) / det;
    let ccw = det > 0.0;
    let tri = if ccw { [x0, y0, x1, y1, x2, y2] } else { [x0, y0, x2, y2, x1, y1] };
    Some(Plane { z0: gv(m.z, a) - gx * x0 - gy * y0, gx, gy, tri })
}

#[derive(Clone, Copy, Debug)]
struct Plane {
    z0: f64,
    gx: f64,
    gy: f64,
    tri: [f64; 6],
}

/// Sutherland–Hodgman: the part of convex polygon `poly` ([x, y, x, y …]) inside the counter-clockwise triangle `tri`.
fn clip_tri(poly: &[f64], tri: &[f64; 6]) -> Option<Vec<f64>> {
    let mut cur = poly.to_vec();
    for e in 0..3 {
        if cur.len() < 6 {
            break;
        }
        let ax = gv(tri, 2 * e);
        let ay = gv(tri, 2 * e + 1);
        let bx = gv(tri, 2 * ((e + 1) % 3));
        let by = gv(tri, 2 * ((e + 1) % 3) + 1);
        let ex = bx - ax;
        let ey = by - ay;
        let mut out: Vec<f64> = Vec::new();
        let n = cur.len() / 2;
        for i in 0..n {
            let j = (i + 1) % n;
            let px = gv(&cur, 2 * i);
            let py = gv(&cur, 2 * i + 1);
            let qx = gv(&cur, 2 * j);
            let qy = gv(&cur, 2 * j + 1);
            let fp = ex * (py - ay) - ey * (px - ax);
            let fq = ex * (qy - ay) - ey * (qx - ax);
            if fp >= 0.0 {
                out.push(px);
                out.push(py);
            }
            if (fp > 0.0 && fq < 0.0) || (fp < 0.0 && fq > 0.0) {
                let u = fp / (fp - fq);
                out.push(px + (qx - px) * u);
                out.push(py + (qy - py) * u);
            }
        }
        cur = out;
    }
    if cur.len() >= 6 { Some(cur) } else { None }
}

fn poly_area(p: &[f64]) -> f64 {
    let mut s = 0.0;
    let n = p.len() / 2;
    for i in 0..n {
        let j = (i + 1) % n;
        s += gv(p, 2 * i) * gv(p, 2 * j + 1) - gv(p, 2 * j) * gv(p, 2 * i + 1);
    }
    s / 2.0
}

struct Part {
    xy: Vec<f64>,
    d: Vec<f64>,
}
struct Split {
    pos: Option<Part>,
    neg: Option<Part>,
    seg: Option<[f64; 4]>,
}

/// Splits a plan polygon with d at its corners by the line d = 0 → positive / negative parts and the zero line's piece.
fn split_zero(xy: &[f64], d: &[f64]) -> Split {
    let n = d.len();
    let mut pos: Option<Part> = None;
    let mut neg: Option<Part> = None;
    let mut seg: Option<[f64; 4]> = None;
    for sign in [1.0f64, -1.0f64] {
        let mut px: Vec<f64> = Vec::new();
        let mut pd: Vec<f64> = Vec::new();
        let mut cross: Vec<f64> = Vec::new();
        for i in 0..n {
            let j = (i + 1) % n;
            let di = gv(d, i);
            let dj = gv(d, j);
            let fp = sign * di;
            let fq = sign * dj;
            if fp >= 0.0 {
                px.push(gv(xy, 2 * i));
                px.push(gv(xy, 2 * i + 1));
                pd.push(di);
            }
            if (fp > 0.0 && fq < 0.0) || (fp < 0.0 && fq > 0.0) {
                let u = fp / (fp - fq);
                let x = gv(xy, 2 * i) + (gv(xy, 2 * j) - gv(xy, 2 * i)) * u;
                let y = gv(xy, 2 * i + 1) + (gv(xy, 2 * j + 1) - gv(xy, 2 * i + 1)) * u;
                px.push(x);
                px.push(y);
                pd.push(0.0);
                cross.push(x);
                cross.push(y);
            }
        }
        let part = if pd.len() >= 3 { Some(Part { xy: px, d: pd }) } else { None };
        if sign > 0.0 {
            pos = part;
            if cross.len() == 4 {
                seg = Some([gv(&cross, 0), gv(&cross, 1), gv(&cross, 2), gv(&cross, 3)]);
            }
        } else {
            neg = part;
        }
    }
    Split { pos, neg, seg }
}

/// The prism volume over a convex polygon on which d is linear: fan triangles, area × mean d at the corners.
fn prism_of(poly: &Part) -> (f64, f64) {
    let n = poly.d.len();
    let mut v = 0.0;
    let mut a = 0.0;
    for k in 1..n.saturating_sub(1) {
        let ax = gv(&poly.xy, 2 * k) - gv(&poly.xy, 0);
        let ay = gv(&poly.xy, 2 * k + 1) - gv(&poly.xy, 1);
        let bx = gv(&poly.xy, 2 * k + 2) - gv(&poly.xy, 0);
        let by = gv(&poly.xy, 2 * k + 3) - gv(&poly.xy, 1);
        let ar = (ax * by - ay * bx).abs() / 2.0;
        a += ar;
        v += ar * (gv(&poly.d, 0) + gv(&poly.d, k) + gv(&poly.d, k + 1)) / 3.0;
    }
    (v, a)
}

// ---------------------------------------------------------------------------------------------------------------- outlines

fn cross3(pts: &[P2], a: usize, b: usize, c: usize) -> f64 {
    let pa = pts.get(a).copied().unwrap_or_default();
    let pb = pts.get(b).copied().unwrap_or_default();
    let pc = pts.get(c).copied().unwrap_or_default();
    (pb.x - pa.x) * (pc.y - pa.y) - (pb.y - pa.y) * (pc.x - pa.x)
}
fn inside3(pts: &[P2], a: usize, b: usize, c: usize, q: usize) -> bool {
    cross3(pts, a, b, q) >= 0.0 && cross3(pts, b, c, q) >= 0.0 && cross3(pts, c, a, q) >= 0.0
}

/// Ear clipping: a simple polygon (either way round) → triangles [[ax,ay,bx,by,cx,cy] counter-clockwise] | None.
pub fn triangulate_outline(pts: &[P2], scale: f64) -> Option<Vec<[f64; 6]>> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let mut area = 0.0;
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or_default();
        let q = pts.get((i + 1) % n).copied().unwrap_or_default();
        area += p.x * q.y - q.x * p.y;
    }
    area /= 2.0;
    if !(area.abs() > 1e-12 * scale * scale) {
        return None;
    }
    if area < 0.0 {
        idx.reverse();
    }
    let mut out: Vec<[f64; 6]> = Vec::new();
    let mut guard = 0usize;
    while idx.len() > 3 && guard < n * n + 10 {
        guard += 1;
        let mut cut = false;
        let m = idx.len();
        for k in 0..m {
            let a = idx.get((k + m - 1) % m).copied().unwrap_or(0);
            let b = idx.get(k).copied().unwrap_or(0);
            let c = idx.get((k + 1) % m).copied().unwrap_or(0);
            if !(cross3(pts, a, b, c) > 1e-14 * scale * scale) {
                continue;
            }
            let mut ear = true;
            for &q in &idx {
                if q == a || q == b || q == c {
                    continue;
                }
                let pq = pts.get(q).copied().unwrap_or_default();
                let pa = pts.get(a).copied().unwrap_or_default();
                let pb = pts.get(b).copied().unwrap_or_default();
                let pc = pts.get(c).copied().unwrap_or_default();
                if (pq.x == pa.x && pq.y == pa.y) || (pq.x == pb.x && pq.y == pb.y) || (pq.x == pc.x && pq.y == pc.y) {
                    continue;
                }
                if inside3(pts, a, b, c, q) {
                    ear = false;
                    break;
                }
            }
            if !ear {
                continue;
            }
            let pa = pts.get(a).copied().unwrap_or_default();
            let pb = pts.get(b).copied().unwrap_or_default();
            let pc = pts.get(c).copied().unwrap_or_default();
            out.push([pa.x, pa.y, pb.x, pb.y, pc.x, pc.y]);
            idx.remove(k);
            cut = true;
            break;
        }
        if !cut {
            let z = (0..idx.len()).find(|&k| {
                let b = idx.get(k).copied().unwrap_or(0);
                let a = idx.get((k + idx.len() - 1) % idx.len()).copied().unwrap_or(0);
                let c = idx.get((k + 1) % idx.len()).copied().unwrap_or(0);
                cross3(pts, a, b, c).abs() <= 1e-14 * scale * scale
            })?;
            idx.remove(z);
        }
    }
    if idx.len() == 3 {
        let a = idx.first().copied().unwrap_or(0);
        let b = idx.get(1).copied().unwrap_or(0);
        let c = idx.get(2).copied().unwrap_or(0);
        if cross3(pts, a, b, c) > 0.0 {
            let pa = pts.get(a).copied().unwrap_or_default();
            let pb = pts.get(b).copied().unwrap_or_default();
            let pc = pts.get(c).copied().unwrap_or_default();
            out.push([pa.x, pa.y, pb.x, pb.y, pc.x, pc.y]);
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn inside_poly(x: f64, y: f64, poly: &[P2]) -> bool {
    let mut o = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let p = poly.get(i).copied().unwrap_or_default();
        let q = poly.get(j).copied().unwrap_or_default();
        if (p.y > y) != (q.y > y) && x < ((q.x - p.x) * (y - p.y)) / (q.y - p.y) + p.x {
            o = !o;
        }
        j = i;
    }
    o
}
fn inside_any(x: f64, y: f64, polys: &[Vec<P2>]) -> bool {
    polys.iter().any(|p| inside_poly(x, y, p))
}

// ---------------------------------------------------------------------------------------------------------------- the two methods

struct Rt {
    tri: [f64; 6],
    bx0: f64,
    bx1: f64,
    by0: f64,
    by1: f64,
}

fn triangle_box(x: &[f64], y: &[f64], tris: &[u32], t: usize) -> [f64; 4] {
    let i = tris.get(3 * t).copied().unwrap_or(0) as usize;
    let j = tris.get(3 * t + 1).copied().unwrap_or(0) as usize;
    let k = tris.get(3 * t + 2).copied().unwrap_or(0) as usize;
    let xi = gv(x, i);
    let xj = gv(x, j);
    let xk = gv(x, k);
    let yi = gv(y, i);
    let yj = gv(y, j);
    let yk = gv(y, k);
    [xi.min(xj).min(xk), xi.max(xj).max(xk), yi.min(yj).min(yk), yi.max(yj).max(yk)]
}

fn clamp_cell(v: f64, hi: usize) -> usize {
    if v.is_nan() {
        return 0;
    }
    let max = hi.saturating_sub(1) as f64;
    let v = v.clamp(0.0, max);
    crate::js::usize_of(v).unwrap_or(0).min(hi.saturating_sub(1))
}

#[allow(clippy::too_many_arguments)]
fn cell_range(
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    min_x: f64,
    min_y: f64,
    gcw: f64,
    gch: f64,
    gx: usize,
    gy: usize,
) -> (usize, usize, usize, usize) {
    let c0 = clamp_cell(((x0 - min_x) / gcw).floor(), gx);
    let c1 = clamp_cell(((x1 - min_x) / gcw).floor(), gx);
    let r0 = clamp_cell(((y0 - min_y) / gch).floor(), gy);
    let r1 = clamp_cell(((y1 - min_y) / gch).floor(), gy);
    (c0, c1, r0, r1)
}

struct Acc {
    cut: Sum,
    fill: Sum,
    cut_a: Sum,
    fill_a: Sum,
    max_cut: f64,
    max_fill: f64,
    count: usize,
    truncated: bool,
    pieces: Vec<Value>,
    zero: Vec<Value>,
}
impl Acc {
    fn new() -> Self {
        Acc {
            cut: Sum::new(),
            fill: Sum::new(),
            cut_a: Sum::new(),
            fill_a: Sum::new(),
            max_cut: 0.0,
            max_fill: 0.0,
            count: 0,
            truncated: false,
            pieces: Vec::new(),
            zero: Vec::new(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn take(&mut self, poly: &[f64], pa: &Plane, pb: &Plane, cx: f64, cy: f64, scale: f64, keep: bool) {
        let m = poly.len() / 2;
        let mut d = Vec::with_capacity(m);
        for i in 0..m {
            let x = gv(poly, 2 * i);
            let y = gv(poly, 2 * i + 1);
            d.push((pb.z0 + pb.gx * x + pb.gy * y) - (pa.z0 + pa.gx * x + pa.gy * y));
        }
        let sp = split_zero(poly, &d);
        if let Some(seg) = sp.seg {
            self.zero.push(json!([seg[0] + cx, seg[1] + cy, seg[2] + cx, seg[3] + cy]));
        }
        let tiny = 1e-12 * scale * scale;
        for (part, sign) in [(sp.pos, 1.0f64), (sp.neg, -1.0f64)] {
            let Some(part) = part else { continue };
            let (v, a) = prism_of(&part);
            if !(a > tiny) {
                continue;
            }
            self.count += 1;
            let mut top = 0.0f64;
            for dv in &part.d {
                top = top.max(dv.abs());
            }
            if sign > 0.0 {
                self.fill.add(v);
                self.fill_a.add(a);
                if top > self.max_fill {
                    self.max_fill = top;
                }
            } else {
                self.cut.add(-v);
                self.cut_a.add(a);
                if top > self.max_cut {
                    self.max_cut = top;
                }
            }
            if keep {
                if self.pieces.len() < MAX_PIECES {
                    let mut xy: Vec<f64> = Vec::with_capacity(part.xy.len());
                    for i in (0..part.xy.len()).step_by(2) {
                        xy.push(gv(&part.xy, i) + cx);
                        xy.push(gv(&part.xy, i + 1) + cy);
                    }
                    self.pieces.push(json!({ "xy": xy, "d": part.d }));
                } else {
                    self.truncated = true;
                }
            }
        }
    }
}

struct OkData {
    method: &'static str,
    cut: f64,
    fill: f64,
    cut_area: f64,
    fill_area: f64,
    max_cut: f64,
    max_fill: f64,
    pieces: Vec<Value>,
    zero: Vec<Value>,
    truncated: bool,
    count: Option<usize>,
    cell: Option<f64>,
    cells: Option<f64>,
    raised: bool,
}

fn prism_method(a: &Surface, b: &Surface, region: Option<&[Vec<P2>]>, keep: bool) -> Result<OkData, &'static str> {
    let ma = mesh_of(a);
    let mb = mesh_of(b);
    let ba = ma.bounds;
    let bb = mb.bounds;
    let mut bmin_x = ba.min_x.max(bb.min_x);
    let mut bmin_y = ba.min_y.max(bb.min_y);
    let mut bmax_x = ba.max_x.min(bb.max_x);
    let mut bmax_y = ba.max_y.min(bb.max_y);
    if let Some(region) = region {
        let (mut rx0, mut ry0, mut rx1, mut ry1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for poly in region {
            for p in poly {
                rx0 = rx0.min(p.x);
                ry0 = ry0.min(p.y);
                rx1 = rx1.max(p.x);
                ry1 = ry1.max(p.y);
            }
        }
        bmin_x = bmin_x.max(rx0);
        bmin_y = bmin_y.max(ry0);
        bmax_x = bmax_x.min(rx1);
        bmax_y = bmax_y.min(ry1);
    }
    let w = bmax_x - bmin_x;
    let h = bmax_y - bmin_y;
    if !(w > 0.0 && h > 0.0) {
        return Err("empty");
    }
    let cx = (bmin_x + bmax_x) / 2.0;
    let cy = (bmin_y + bmax_y) / 2.0;
    let scale = w.max(h);
    let mut rtris: Option<Vec<Rt>> = None;
    if let Some(region) = region.filter(|r| !r.is_empty()) {
        let mut out: Vec<Rt> = Vec::new();
        for poly in region {
            let pts: Vec<P2> = poly.iter().map(|p| P2 { x: p.x - cx, y: p.y - cy }).collect();
            let Some(tr) = triangulate_outline(&pts, scale) else { return Err("outline") };
            for t in tr {
                let bx0 = t
                    .first()
                    .copied()
                    .unwrap_or(f64::NAN)
                    .min(t.get(2).copied().unwrap_or(f64::NAN))
                    .min(t.get(4).copied().unwrap_or(f64::NAN));
                let bx1 = t
                    .first()
                    .copied()
                    .unwrap_or(f64::NAN)
                    .max(t.get(2).copied().unwrap_or(f64::NAN))
                    .max(t.get(4).copied().unwrap_or(f64::NAN));
                let by0 = t
                    .get(1)
                    .copied()
                    .unwrap_or(f64::NAN)
                    .min(t.get(3).copied().unwrap_or(f64::NAN))
                    .min(t.get(5).copied().unwrap_or(f64::NAN));
                let by1 = t
                    .get(1)
                    .copied()
                    .unwrap_or(f64::NAN)
                    .max(t.get(3).copied().unwrap_or(f64::NAN))
                    .max(t.get(5).copied().unwrap_or(f64::NAN));
                out.push(Rt { tri: t, bx0, bx1, by0, by1 });
            }
        }
        rtris = Some(out);
    }
    // an index of the comparison's triangles
    let cell = (scale / 2000.0).max(((w * h) / (mb.n_t.max(1) as f64)).sqrt() * 1.5);
    let gxf = (w / cell).ceil();
    let gyf = (h / cell).ceil();
    let gx = crate::js::usize_of(gxf.clamp(1.0, 2000.0)).unwrap_or(1).clamp(1, 2000);
    let gy = crate::js::usize_of(gyf.clamp(1.0, 2000.0)).unwrap_or(1).clamp(1, 2000);
    let gcw = w / (gx as f64);
    let gch = h / (gy as f64);
    let mut grid: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut planes_b: Vec<Option<Option<Plane>>> = vec![None; mb.n_t];
    let mut box_b: Vec<[f64; 4]> = vec![[0.0; 4]; mb.n_t];
    for (t, slot) in box_b.iter_mut().enumerate() {
        let bx = triangle_box(&mb.x, &mb.y, mb.tris, t);
        *slot = bx;
        let (x0, x1, y0, y1) = (bx[0], bx[1], bx[2], bx[3]);
        if x1 < bmin_x || x0 > bmax_x || y1 < bmin_y || y0 > bmax_y {
            continue;
        }
        let (c0, c1, r0, r1) = cell_range(x0, x1, y0, y1, bmin_x, bmin_y, gcw, gch, gx, gy);
        for r in r0..=r1 {
            for c in c0..=c1 {
                grid.entry(r * gx + c).or_default().push(t);
            }
        }
    }
    let mut stamp: Vec<usize> = vec![usize::MAX; mb.n_t];
    let mut acc = Acc::new();
    let tiny = 1e-12 * scale * scale;
    for ta in 0..ma.n_t {
        let bx = triangle_box(&ma.x, &ma.y, ma.tris, ta);
        let (x0, x1, y0, y1) = (bx[0], bx[1], bx[2], bx[3]);
        if x1 < bmin_x || x0 > bmax_x || y1 < bmin_y || y0 > bmax_y {
            continue;
        }
        let Some(pa) = plane_of(&ma, ta, cx, cy) else { continue };
        let (c0, c1, r0, r1) = cell_range(x0, x1, y0, y1, bmin_x, bmin_y, gcw, gch, gx, gy);
        for r in r0..=r1 {
            for c in c0..=c1 {
                let Some(list) = grid.get(&(r * gx + c)) else { continue };
                for &tb in list {
                    if stamp.get(tb).copied().unwrap_or(0) == ta {
                        continue;
                    }
                    if let Some(s) = stamp.get_mut(tb) {
                        *s = ta;
                    }
                    let bbx = box_b.get(tb).copied().unwrap_or([f64::NAN; 4]);
                    if bbx[1] < x0 || bbx[0] > x1 || bbx[3] < y0 || bbx[2] > y1 {
                        continue;
                    }
                    let pb = match planes_b.get(tb).and_then(|p| p.as_ref()) {
                        Some(p) => *p,
                        None => {
                            let p = plane_of(&mb, tb, cx, cy);
                            if let Some(slot) = planes_b.get_mut(tb) {
                                *slot = Some(p);
                            }
                            p
                        }
                    };
                    let Some(pb) = pb else { continue };
                    let Some(poly) = clip_tri(&pa.tri, &pb.tri) else { continue };
                    if !(poly_area(&poly).abs() > tiny) {
                        continue;
                    }
                    if let Some(rtris) = rtris.as_ref() {
                        let (mut px0, mut px1, mut py0, mut py1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
                        for q in (0..poly.len()).step_by(2) {
                            let x = gv(&poly, q);
                            let y = gv(&poly, q + 1);
                            px0 = px0.min(x);
                            px1 = px1.max(x);
                            py0 = py0.min(y);
                            py1 = py1.max(y);
                        }
                        for rt in rtris {
                            if rt.bx1 < px0 || rt.bx0 > px1 || rt.by1 < py0 || rt.by0 > py1 {
                                continue;
                            }
                            if let Some(sub) = clip_tri(&poly, &rt.tri)
                                && poly_area(&sub).abs() > tiny
                            {
                                acc.take(&sub, &pa, &pb, cx, cy, scale, keep);
                            }
                        }
                    } else {
                        acc.take(&poly, &pa, &pb, cx, cy, scale, keep);
                    }
                }
            }
        }
    }
    Ok(OkData {
        method: "prism",
        cut: acc.cut.v(),
        fill: acc.fill.v(),
        cut_area: acc.cut_a.v(),
        fill_area: acc.fill_a.v(),
        max_cut: acc.max_cut,
        max_fill: acc.max_fill,
        pieces: acc.pieces,
        zero: acc.zero,
        truncated: acc.truncated,
        count: Some(acc.count),
        cell: None,
        cells: None,
        raised: false,
    })
}

fn nice_cell(v: f64) -> f64 {
    if !(v > 0.0) {
        return 1.0;
    }
    let p = pow(10.0, log10(v).floor());
    let m = v / p;
    (if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }) * p
}

fn grid_method(base: &Surface, comp: &Surface, region: Option<&[Vec<P2>]>, cell_in: f64, keep: bool) -> Result<OkData, &'static str> {
    let ba = base.bounds();
    let bb = comp.bounds();
    let mut bmin_x = ba.min_x.max(bb.min_x);
    let mut bmin_y = ba.min_y.max(bb.min_y);
    let mut bmax_x = ba.max_x.min(bb.max_x);
    let mut bmax_y = ba.max_y.min(bb.max_y);
    if let Some(region) = region {
        let (mut rx0, mut ry0, mut rx1, mut ry1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for poly in region {
            for p in poly {
                rx0 = rx0.min(p.x);
                ry0 = ry0.min(p.y);
                rx1 = rx1.max(p.x);
                ry1 = ry1.max(p.y);
            }
        }
        bmin_x = bmin_x.max(rx0);
        bmin_y = bmin_y.max(ry0);
        bmax_x = bmax_x.min(rx1);
        bmax_y = bmax_y.min(ry1);
    }
    let w = bmax_x - bmin_x;
    let h = bmax_y - bmin_y;
    if !(w > 0.0 && h > 0.0) {
        return Err("empty");
    }
    let mut c = if cell_in > 0.0 { cell_in } else { nice_cell(((w * h) / 250_000.0).sqrt()) };
    let mut raised = false;
    while (w / c) * (h / c) > 4e6 {
        c *= 2.0;
        raised = true;
    }
    let i0 = (bmin_x / c).floor();
    let i1 = (bmax_x / c).ceil();
    let j0 = (bmin_y / c).floor();
    let j1 = (bmax_y / c).ceil();
    let mut cut = Sum::new();
    let mut fill = Sum::new();
    let mut cells = 0.0f64;
    let mut nc = 0.0f64;
    let mut nf = 0.0f64;
    let mut max_cut = 0.0f64;
    let mut max_fill = 0.0f64;
    let mut truncated = false;
    let mut pieces: Vec<Value> = Vec::new();
    let a = c * c;
    let mut j = j0;
    while j < j1 {
        let y = (j + 0.5) * c;
        let mut i = i0;
        while i < i1 {
            let x = (i + 0.5) * c;
            i += 1.0;
            if let Some(region) = region
                && !inside_any(x, y, region)
            {
                continue;
            }
            let z0 = base.z_at(x, y);
            let z1 = comp.z_at(x, y);
            let (Some(z0), Some(z1)) = (z0, z1) else { continue };
            cells += 1.0;
            let dz = z1 - z0;
            if dz > 0.0 {
                fill.add(dz * a);
                nf += 1.0;
                if dz > max_fill {
                    max_fill = dz;
                }
            } else if dz < 0.0 {
                cut.add(-dz * a);
                nc += 1.0;
                if -dz > max_cut {
                    max_cut = -dz;
                }
            }
            if keep {
                if pieces.len() < MAX_PIECES {
                    pieces.push(json!({
                        "xy": [x - c / 2.0, y - c / 2.0, x + c / 2.0, y - c / 2.0, x + c / 2.0, y + c / 2.0, x - c / 2.0, y + c / 2.0],
                        "d": [dz, dz, dz, dz],
                    }));
                } else {
                    truncated = true;
                }
            }
        }
        j += 1.0;
    }
    Ok(OkData {
        method: "grid",
        cut: cut.v(),
        fill: fill.v(),
        cut_area: nc * a,
        fill_area: nf * a,
        max_cut,
        max_fill,
        pieces,
        zero: Vec::new(),
        truncated,
        count: None,
        cell: Some(c),
        cells: Some(cells),
        raised,
    })
}

/// Options of [`compare_surfaces`] (`compareSurfaces(base, comp, { method, cell, region, shrink, swell, keep })`).
#[derive(Clone, Debug)]
pub struct CompareOpts {
    pub method: String,
    pub cell: f64,
    pub region: Option<Vec<Vec<P2>>>,
    pub shrink: f64,
    pub swell: f64,
    pub keep: bool,
}
impl Default for CompareOpts {
    fn default() -> Self {
        CompareOpts { method: "prism".into(), cell: 0.0, region: None, shrink: 0.0, swell: 0.0, keep: true }
    }
}

fn fin_or0(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// The whole comparison (see the header). base / comp are TIN surfaces.
pub fn compare_surfaces(base: Option<&Surface>, comp: Option<&Surface>, o: &CompareOpts) -> Value {
    let (Some(base), Some(comp)) = (base, comp) else {
        return json!({ "ok": false, "why": "nosurface" });
    };
    let rg: Option<Vec<Vec<P2>>> =
        o.region.as_ref().map(|r| r.iter().filter(|p| p.len() >= 3).cloned().collect::<Vec<_>>()).filter(|r| !r.is_empty());
    let t0 = cc_clock::now_ms();
    let r = if o.method == "grid" {
        grid_method(base, comp, rg.as_deref(), if o.cell.is_finite() { o.cell } else { 0.0 }, o.keep)
    } else {
        prism_method(base, comp, rg.as_deref(), o.keep)
    };
    let r = match r {
        Ok(r) => r,
        Err(why) => return json!({ "ok": false, "why": why }),
    };
    let s = fin_or0(o.shrink).clamp(0.0, 99.0);
    let w = fin_or0(o.swell).clamp(0.0, 500.0);
    let net = r.fill - r.cut;
    let area = r.cut_area + r.fill_area;
    let usable = r.cut * (1.0 - s / 100.0);
    let net_after_shrink = usable - r.fill;
    let loose = r.cut * (1.0 + w / 100.0);
    let ms = cc_clock::now_ms() - t0;
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(true));
    m.insert("method".into(), Value::String(r.method.into()));
    m.insert("cut".into(), jnum(r.cut));
    m.insert("fill".into(), jnum(r.fill));
    m.insert("cutArea".into(), jnum(r.cut_area));
    m.insert("fillArea".into(), jnum(r.fill_area));
    m.insert("maxCut".into(), jnum(r.max_cut));
    m.insert("maxFill".into(), jnum(r.max_fill));
    if let Some(count) = r.count {
        m.insert("count".into(), jnum(count as f64));
    }
    if let Some(cell) = r.cell {
        m.insert("cell".into(), jnum(cell));
    }
    if let Some(cells) = r.cells {
        m.insert("cells".into(), jnum(cells));
    }
    if r.method == "grid" {
        m.insert("raised".into(), Value::Bool(r.raised));
    }
    m.insert("pieces".into(), Value::Array(r.pieces));
    m.insert("zero".into(), Value::Array(r.zero));
    m.insert("truncated".into(), Value::Bool(r.truncated));
    m.insert("net".into(), jnum(net));
    m.insert("area".into(), jnum(area));
    m.insert("shrink".into(), jnum(s));
    m.insert("swell".into(), jnum(w));
    m.insert("usable".into(), jnum(usable));
    m.insert("netAfterShrink".into(), jnum(net_after_shrink));
    m.insert("loose".into(), jnum(loose));
    m.insert("ms".into(), jnum(ms));
    Value::Object(m)
}

// ---------------------------------------------------------------------------------------------------------------- depth bands

fn nice_step(v: f64) -> f64 {
    if !(v > 0.0) {
        return 1.0;
    }
    let p = pow(10.0, log10(v).floor());
    let m = v / p;
    (if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    }) * p
}

fn or0(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() { 0.0 } else { v }
}

/// The bands a depth is colored by: `bands(maxCut, maxFill)` → `{ step, edges, nc, nf }`.
pub fn bands(max_cut: f64, max_fill: f64) -> Value {
    let mc = or0(max_cut);
    let mf = or0(max_fill);
    let top = mc.max(mf);
    let q = top / 4.0;
    let step = nice_step(if q == 0.0 || q.is_nan() { 1.0 } else { q });
    let nc = (mc / step - 1e-9).ceil().clamp(1.0, 8.0);
    let nf = (mf / step - 1e-9).ceil().clamp(1.0, 8.0);
    let mut edges: Vec<Value> = Vec::new();
    let mut k = -nc;
    while k <= nf {
        edges.push(jnum(k * step));
        k += 1.0;
    }
    json!({ "step": jnum(step), "edges": edges, "nc": jnum(nc), "nf": jnum(nf) })
}

/// The band number of a depth (index of the band between edges[k] and edges[k+1]); d = 0 belongs to fill's first band.
pub fn band_of(bd: &Value, d: f64) -> f64 {
    let step = crate::js::numf(bd.get("step"));
    let nc = crate::js::numf(bd.get("nc"));
    let nf = crate::js::numf(bd.get("nf"));
    let k = (d / step + 1e-9).floor();
    if k.is_nan() {
        return f64::NAN;
    }
    k.clamp(-nc, nf - 1.0)
}

// ---------------------------------------------------------------------------------------------------------------- the table as CSV

fn q_cell(s: &str) -> String {
    let needs = s.chars().any(|c| matches!(c, '"' | ',' | '\n' | '\r'));
    let leading = s.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t'));
    let number_like = {
        let mut cs = s.chars().peekable();
        if matches!(cs.peek(), Some('+' | '-')) {
            cs.next();
        }
        let mut digits = 0usize;
        while cs.peek().is_some_and(char::is_ascii_digit) {
            cs.next();
            digits += 1;
        }
        let ok = if digits == 0 {
            false
        } else if cs.peek() == Some(&'.') {
            cs.next();
            let mut frac = 0usize;
            while cs.peek().is_some_and(char::is_ascii_digit) {
                cs.next();
                frac += 1;
            }
            frac > 0
        } else {
            true
        };
        ok && cs.peek().is_none()
    };
    if needs || (leading && !number_like) {
        let mut out = String::from("\"");
        for c in s.chars() {
            if c == '"' {
                out.push_str("\"\"");
            } else {
                out.push(c);
            }
        }
        out.push('"');
        out
    } else {
        s.to_string()
    }
}

fn fixed_field(res: &Value, k: &str, d: usize) -> String {
    match res.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()) {
        Some(v) => to_fixed(v, d),
        None => String::new(),
    }
}

/// The result table as CSV. info = { title, base, comp, outline, method, unitLen, unitVol, unitArea, date, words? }.
pub fn volume_csv(res: &Value, info: &Value) -> String {
    let mut w: Map<String, Value> = Map::new();
    for (k, v) in CSV_WORDS {
        w.insert(k.to_string(), Value::String(v.to_string()));
    }
    if let Some(ow) = info.get("words").and_then(Value::as_object) {
        for (k, v) in ow {
            w.insert(k.clone(), v.clone());
        }
    }
    let word = |k: &str| -> String {
        match w.get(k) {
            Some(v) => to_js_string(v),
            None => "undefined".into(),
        }
    };
    let field = |k: &str| -> String {
        match info.get(k) {
            Some(v) => to_js_string(v),
            None => "undefined".into(),
        }
    };
    let mut rows: Vec<Vec<String>> = vec![
        vec![word("item"), word("value"), word("unit")],
        vec![word("title"), field("title"), String::new()],
        vec![word("base"), field("base"), String::new()],
        vec![word("comp"), field("comp"), String::new()],
        vec![word("outline"), field("outline"), String::new()],
        vec![word("method"), field("method"), String::new()],
    ];
    if res.get("method").and_then(Value::as_str) == Some("grid") {
        rows.push(vec![word("cell"), fixed_field(res, "cell", 4), field("unitLen")]);
        rows.push(vec![
            word("cells"),
            match res.get("cells") {
                Some(v) => to_js_string(v),
                None => "undefined".into(),
            },
            String::new(),
        ]);
    }
    rows.push(vec![word("cut"), fixed_field(res, "cut", 4), field("unitVol")]);
    rows.push(vec![word("fill"), fixed_field(res, "fill", 4), field("unitVol")]);
    rows.push(vec![word("net"), fixed_field(res, "net", 4), field("unitVol")]);
    rows.push(vec![word("cutArea"), fixed_field(res, "cutArea", 4), field("unitArea")]);
    rows.push(vec![word("fillArea"), fixed_field(res, "fillArea", 4), field("unitArea")]);
    rows.push(vec![word("maxCut"), fixed_field(res, "maxCut", 4), field("unitLen")]);
    rows.push(vec![word("maxFill"), fixed_field(res, "maxFill", 4), field("unitLen")]);
    rows.push(vec![word("shrink"), fixed_field(res, "shrink", 2), "%".to_string()]);
    rows.push(vec![word("swell"), fixed_field(res, "swell", 2), "%".to_string()]);
    rows.push(vec![word("usable"), fixed_field(res, "usable", 4), field("unitVol")]);
    rows.push(vec![word("netAfterShrink"), fixed_field(res, "netAfterShrink", 4), field("unitVol")]);
    rows.push(vec![word("loose"), fixed_field(res, "loose", 4), field("unitVol")]);
    if truthy(info.get("date")) {
        rows.push(vec![word("date"), field("date"), String::new()]);
    }
    let body: Vec<String> = rows.iter().map(|r| r.iter().map(|c| q_cell(c)).collect::<Vec<_>>().join(",")).collect();
    let mut out = body.join("\r\n");
    out.push_str("\r\n");
    out
}

/// CSV text → rows of cells (reads back what volumeCsv wrote).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut inq = false;
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        let ch = chars.get(i).copied().unwrap_or('\0');
        if inq {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cur.push('"');
                    i += 1;
                } else {
                    inq = false;
                }
            } else {
                cur.push(ch);
            }
        } else if ch == '"' {
            inq = true;
        } else if ch == ',' {
            row.push(std::mem::take(&mut cur));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(std::mem::take(&mut cur));
            if row.len() > 1 || row.first().is_some_and(|s| !s.is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            cur.push(ch);
        }
        i += 1;
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        rows.push(row);
    }
    rows
}

// ---------------------------------------------------------------------------------------------------------------- the project's side

fn valid_key(s: &str) -> bool {
    crate::js::test(re!("^(eg|fg|sf\\d{1,18})$"), s)
}
fn valid_outline(s: &str) -> bool {
    crate::js::test(re!("^(boundary|(pc|ft)[A-Za-z0-9_-]{1,24})$"), s)
}

/// A volume surface from the file (untrusted) → a clean record | None.
pub fn clean_vol_surface(o: Option<&Value>) -> Option<Value> {
    let o = o?.as_object()?;
    let id = crate::js::string_of(o.get("id"));
    let base = crate::js::string_of(o.get("base"));
    let comp = crate::js::string_of(o.get("comp"));
    if !crate::js::test(re!("^vs\\d{1,18}$"), &id) || !valid_key(&base) || !valid_key(&comp) || base == comp {
        return None;
    }
    let name = match o.get("name") {
        Some(Value::String(s)) => slice16(trim(&strip_controls(s, " ")), 120),
        _ => String::new(),
    };
    let num = |v: Option<&Value>, lo: f64, hi: f64| -> f64 {
        match fin(v) {
            Some(x) if x >= lo && x <= hi => x,
            _ => 0.0,
        }
    };
    let mut m = Map::new();
    m.insert("id".into(), Value::String(id.clone()));
    m.insert("name".into(), Value::String(if name.is_empty() { id } else { name }));
    m.insert("base".into(), Value::String(base));
    m.insert("comp".into(), Value::String(comp));
    if let Some(Value::String(s)) = o.get("outline")
        && valid_outline(s)
    {
        m.insert("outline".into(), Value::String(s.clone()));
    }
    let grid = o.get("method").and_then(Value::as_str) == Some("grid");
    m.insert("method".into(), Value::String(if grid { "grid".into() } else { "prism".into() }));
    if grid
        && let Some(c) = fin(o.get("cell"))
        && c > 0.0
        && c < 1e7
    {
        m.insert("cell".into(), jnum(c));
    }
    let sh = num(o.get("shrink"), 0.0, 99.0);
    if sh != 0.0 {
        m.insert("shrink".into(), o.get("shrink").cloned().unwrap_or(jnum(sh)));
    }
    let sw = num(o.get("swell"), 0.0, 500.0);
    if sw != 0.0 {
        m.insert("swell".into(), o.get("swell").cloned().unwrap_or(jnum(sw)));
    }
    m.insert("show".into(), Value::Bool(o.get("show") != Some(&Value::Bool(false))));
    if o.get("spots") == Some(&Value::Bool(true)) {
        m.insert("spots".into(), Value::Bool(true));
    }
    Some(Value::Object(m))
}

/// `cleanVolList(list)` → the clean records (at most 40, a repeated id dropped).
pub fn clean_vol_list(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for x in arr(list).iter().take(MAX_VOL) {
        let Some(c) = clean_vol_surface(Some(x)) else { continue };
        let Some(id) = c.get("id").and_then(Value::as_str).map(str::to_string) else { continue };
        if seen.insert(id) {
            out.push(c);
        }
    }
    out
}

enum Holder {
    Eg(std::sync::Arc<crate::tin::Built>),
    Fg(std::sync::Arc<crate::project::GradedResult>),
    Extra(Box<crate::tin::Built>),
    None,
}
impl Holder {
    fn surface(&self) -> Option<&Surface> {
        match self {
            Holder::Eg(b) => b.surface.as_ref(),
            Holder::Fg(g) => g.surface.as_deref(),
            Holder::Extra(b) => b.surface.as_ref(),
            Holder::None => None,
        }
    }
}

impl crate::project::Project {
    /// `volSurfaces()`.
    pub fn vol_surfaces(&self) -> Vec<Value> {
        arr(self.state.get("volSurfaces")).to_vec()
    }
    fn vol_holder(&mut self, key: &str) -> Holder {
        if key == "eg" {
            return Holder::Eg(self.eg());
        }
        if key == "fg" {
            return Holder::Fg(self.graded());
        }
        if crate::js::test(re!("^sf\\d+$"), key) {
            return Holder::Extra(Box::new(self.extra_built(key)));
        }
        Holder::None
    }
    /// `volChoices(words)`: every surface that can be compared (the proposed one only when something grades).
    pub fn vol_choices(&mut self) -> Vec<Value> {
        self.vol_choices_words(&t("sv.eg", &[]), &t("sv.fg", &[]))
    }
    /// `volChoices(words)` with explicit words.
    pub fn vol_choices_words(&mut self, eg_word: &str, fg_word: &str) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let state_name =
            self.state.get("surface").and_then(|s| s.get("name")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        let eg_name = state_name.unwrap_or_else(|| if eg_word.is_empty() { "Existing ground".into() } else { eg_word.to_string() });
        out.push(json!({ "key": "eg", "kind": "ground", "name": eg_name }));
        if self.graded().surface.is_some() {
            let fg_name = if fg_word.is_empty() { "Proposed ground".to_string() } else { fg_word.to_string() };
            out.push(json!({ "key": "fg", "kind": "proposed", "name": fg_name }));
        }
        for m in self.extra_list() {
            if let Some(id) = m.get("id").cloned() {
                out.push(json!({ "key": id, "kind": "extra", "name": m.get("name").cloned().unwrap_or(Value::Null) }));
            }
        }
        out
    }
    /// `volSurfaceOf(key)`: the surface behind a choice (a clone of the project's own TIN).
    pub fn vol_surface_of(&mut self, key: &str) -> Option<Surface> {
        self.vol_holder(key).surface().cloned()
    }
    /// `volOutlines()`: where a comparison can stay inside — the boundary, parcels and closed feature lines.
    pub fn vol_outlines(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let s = &self.state;
        let poly_of = |pts: &[Value]| -> Vec<Value> {
            pts.iter().map(|p| json!({ "x": jnum(crate::js::numf(p.get("x"))), "y": jnum(crate::js::numf(p.get("y"))) })).collect()
        };
        if let Some(b) = s.get("surface").and_then(|sf| sf.get("boundary")).and_then(Value::as_array)
            && b.len() >= 3
        {
            out.push(json!({ "key": "boundary", "kind": "boundary", "name": "", "poly": poly_of(b) }));
        }
        for pc in arr(s.get("parcels")) {
            let pts = arr(pc.get("pts"));
            if pts.len() >= 3 {
                let id = crate::js::string_of(pc.get("id"));
                let name = pc.get("name").filter(|v| truthy(Some(v))).map(|v| crate::js::string_of(Some(v))).unwrap_or_else(|| id.clone());
                out.push(json!({ "key": format!("pc{id}"), "kind": "parcel", "name": name, "poly": poly_of(pts) }));
            }
        }
        for f in arr(s.get("features")) {
            let pts = arr(f.get("pts"));
            if truthy(f.get("closed")) && pts.len() >= 3 {
                let id = crate::js::string_of(f.get("id"));
                let name = f.get("name").filter(|v| truthy(Some(v))).map(|v| crate::js::string_of(Some(v))).unwrap_or_else(|| id.clone());
                out.push(json!({ "key": format!("ft{id}"), "kind": "line", "name": name, "poly": poly_of(pts) }));
            }
        }
        out
    }
    /// `volCompare(rec, {keep})`: a record { base, comp, outline?, method, cell?, shrink?, swell? } worked out now.
    pub fn vol_compare(&mut self, rec: &Value, keep: bool) -> Value {
        let base_key = crate::js::string_of(rec.get("base"));
        let comp_key = crate::js::string_of(rec.get("comp"));
        let holder_a = self.vol_holder(&base_key);
        let holder_b = self.vol_holder(&comp_key);
        let (Some(sa), Some(sb)) = (holder_a.surface(), holder_b.surface()) else {
            return json!({ "ok": false, "why": "nosurface" });
        };
        let outline = rec.get("outline").filter(|v| truthy(Some(v)));
        let mut region: Option<Vec<Vec<P2>>> = None;
        if let Some(ov) = outline {
            let outlines = self.vol_outlines();
            let Some(o) = outlines.iter().find(|o| o.get("key") == Some(ov)) else {
                return json!({ "ok": false, "why": "nooutline" });
            };
            let poly: Vec<P2> =
                arr(o.get("poly")).iter().map(|p| P2 { x: crate::js::numf(p.get("x")), y: crate::js::numf(p.get("y")) }).collect();
            region = Some(vec![poly]);
        }
        let opts = CompareOpts {
            method: rec.get("method").and_then(Value::as_str).unwrap_or("prism").to_string(),
            cell: rec.get("cell").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0),
            region,
            shrink: rec.get("shrink").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0),
            swell: rec.get("swell").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0),
            keep,
        };
        compare_surfaces(Some(sa), Some(sb), &opts)
    }
    /// `volResult(id)` → the stored volume surface worked out again, or None when there is no such record.
    pub fn vol_result(&mut self, id: &str) -> Option<Value> {
        let r = self.vol_surfaces().into_iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id))?;
        Some(self.vol_compare(&r, true))
    }
    /// `addVolSurface(label, rec)` → its id, or None (unclean or 40 already). ONE undo step.
    pub fn add_vol_surface(&mut self, label: &str, rec: &Value) -> Option<String> {
        let mut r = rec.clone();
        if let Some(o) = r.as_object_mut() {
            o.insert("id".into(), Value::String("vs0".into()));
        }
        let mut c = clean_vol_surface(Some(&r))?;
        if self.vol_surfaces().len() >= MAX_VOL {
            return None;
        }
        let seq = self.state.get("seq").map_or(f64::NAN, crate::js::to_number);
        let id = format!("vs{}", num_to_string(seq));
        if let Some(o) = c.as_object_mut() {
            o.insert("id".into(), Value::String(id.clone()));
        }
        self.change(label, &mut |s: &mut Value| {
            if let Some(o) = s.as_object_mut() {
                o.insert("seq".into(), jnum(seq + 1.0));
                if !o.get("volSurfaces").is_some_and(Value::is_array) {
                    o.insert("volSurfaces".into(), Value::Array(Vec::new()));
                }
            }
            if let Some(a) = s.get_mut("volSurfaces").and_then(Value::as_array_mut) {
                a.push(c.clone());
            }
        });
        Some(id)
    }
    /// `removeVolSurface(label, id)`.
    pub fn remove_vol_surface(&mut self, label: &str, id: &str) -> bool {
        if !self.vol_surfaces().iter().any(|x| x.get("id").and_then(Value::as_str) == Some(id)) {
            return false;
        }
        let id_s = id.to_string();
        self.change(label, &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("volSurfaces").and_then(Value::as_array_mut) {
                a.retain(|x| x.get("id").and_then(Value::as_str) != Some(id_s.as_str()));
            }
            if s.get("volSurfaces").and_then(Value::as_array).is_some_and(Vec::is_empty)
                && let Some(o) = s.as_object_mut()
            {
                o.shift_remove("volSurfaces");
            }
        })
    }
    /// `setVolSurface(label, id, patch)` (a false, null or empty value removes the key; show: false stays false).
    pub fn set_vol_surface(&mut self, label: &str, id: &str, patch: &Value) -> bool {
        if !self.vol_surfaces().iter().any(|x| x.get("id").and_then(Value::as_str) == Some(id)) {
            return false;
        }
        let patch_obj = patch.as_object().cloned().unwrap_or_default();
        let id_s = id.to_string();
        self.change(label, &mut |s: &mut Value| {
            if let Some(r) = s
                .get_mut("volSurfaces")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id_s.as_str())))
                && let Some(ro) = r.as_object_mut()
            {
                for (k, v) in &patch_obj {
                    if v == &Value::Bool(false) || v.is_null() || v.as_str() == Some("") {
                        ro.shift_remove(k);
                    } else {
                        ro.insert(k.clone(), v.clone());
                    }
                }
                if patch_obj.get("show") == Some(&Value::Bool(false)) {
                    ro.insert("show".into(), Value::Bool(false));
                }
            }
        })
    }
}
