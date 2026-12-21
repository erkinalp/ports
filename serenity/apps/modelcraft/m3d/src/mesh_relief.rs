//! `mesh/relief.js` (0.14 MW.130) — the Relief modifier's maths: a pattern as real shape. Each pattern is a pure, tiling
//! height(u, v) → 0…1; every vertex moves along its averaged normal by depth × height, so the topology does not change
//! and a closed mesh stays closed. Ported one-for-one from `modelcraft-v0.14.0/app/mesh/relief.js`: PATTERNS, PERIOD,
//! samplePicture, height, edgeLengths, coarseLimit, levelsFor, ballFace, ballPlan and relief (box, uv and ball lays).

use crate::js;
use crate::jsmath::JsMath;
use crate::mesh_ops::vertex_normals;
use crate::mesh_ws::{Bounds, Mesh};
use serde_json::Value;

pub const PATTERNS: [&str; 7] = ["grooves", "knurl", "honeycomb", "bumps", "cells", "bricks", "picture"];
const R3: f64 = 1.7320508075688772;
const CELLS: f64 = 8.0;

/// `PERIOD[pattern]`: the pattern repeats after [pu, pv].
pub fn period(pattern: &str) -> [f64; 2] {
    match pattern {
        "honeycomb" => [1.0, R3],
        "cells" => [CELLS, CELLS],
        "bricks" => [1.0, 2.0 / 3.0],
        _ => [1.0, 1.0],
    }
}

#[inline]
fn clamp01(x: f64) -> f64 {
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}
#[inline]
fn frac(x: f64) -> f64 {
    x - x.floor()
}
#[inline]
fn fmod(a: f64, n: f64) -> f64 {
    ((a % n) + n) % n
}
/// `wave(x)`: 0 at whole numbers, 1 half way.
#[inline]
fn wave(x: f64) -> f64 {
    1.0 - (2.0 * frac(x) - 1.0).abs()
}
#[inline]
fn imul(a: i32, b: i32) -> i32 {
    a.wrapping_mul(b)
}
/// `hash(i, j, seed, k)`: a 32-bit integer mix to 0…1 (Math.imul semantics kept exactly).
fn hash(i: f64, j: f64, seed: i32, k: i32) -> f64 {
    let (i, j) = (i as i32, j as i32);
    let mut h = imul(i, 374761393).wrapping_add(imul(j, 668265263)).wrapping_add(imul(seed, 1442695041)).wrapping_add(imul(k, 1274126177));
    h = imul(h ^ ((h as u32 >> 13) as i32), 1274126177);
    let u = (h ^ ((h as u32 >> 16) as i32)) as u32;
    f64::from(u) / 4294967296.0
}

/// A picture as grey bytes, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// `samplePicture(im, u, v)`: bilinear and repeating; one copy is 1 × h / w, its bottom at v = 0.
pub fn sample_picture(im: &Picture, u: f64, v: f64) -> f64 {
    let (w, h) = (im.w as f64, im.h as f64);
    let tall = h / w;
    let x = frac(u) * w - 0.5;
    let y = (1.0 - frac(v / tall)) * h - 0.5;
    let xi = x.floor();
    let yi = y.floor();
    let tx = x - xi;
    let ty = y - yi;
    let get = |px: i32, py: i32| -> f64 {
        let xx = fmod(px as f64, w) as usize;
        let yy = fmod(py as f64, h) as usize;
        im.data.get(yy * im.w + xx).copied().unwrap_or(0) as f64
    };
    let (xi, yi) = (xi as i32, yi as i32);
    let p00 = get(xi, yi);
    let p10 = get(xi + 1, yi);
    let p01 = get(xi, yi + 1);
    let p11 = get(xi + 1, yi + 1);
    ((p00 * (1.0 - tx) + p10 * tx) * (1.0 - ty) + (p01 * (1.0 - tx) + p11 * tx) * ty) / 255.0
}

fn base_height(pattern: &str, u: f64, v: f64, seed: i32) -> f64 {
    match pattern {
        "knurl" => js::min(wave(u + v), wave(u - v)),
        "honeycomb" => {
            let row = R3 / 2.0;
            let j0 = js::round(v / row) as i32;
            let mut bx = 0.0;
            let mut by = 0.0;
            let mut best = f64::INFINITY;
            for j in (j0 - 1)..=(j0 + 1) {
                let off = fmod(j as f64, 2.0) / 2.0;
                let dx = u - (js::round(u - off) + off);
                let dy = v - j as f64 * row;
                let d = dx * dx + dy * dy;
                if d < best {
                    best = d;
                    bx = dx;
                    by = dy;
                }
            }
            let hex = js::max(js::max(bx.abs(), (bx / 2.0 + by * row).abs()), (bx / 2.0 - by * row).abs());
            clamp01((0.47 - hex) / 0.12)
        }
        "bumps" => {
            let r = js::hypot2(frac(u) - 0.5, frac(v) - 0.5) / 0.45;
            if r < 1.0 { (1.0 - r * r).sqrt() } else { 0.0 }
        }
        "cells" => {
            let iu = u.floor() as i32;
            let iv = v.floor() as i32;
            let mut f1 = f64::INFINITY;
            let mut f2 = f64::INFINITY;
            for j in (iv - 2)..=(iv + 2) {
                for i in (iu - 2)..=(iu + 2) {
                    let a = fmod(i as f64, CELLS);
                    let b = fmod(j as f64, CELLS);
                    let d = js::hypot2(u - i as f64 - 0.1 - 0.8 * hash(a, b, seed, 1), v - j as f64 - 0.1 - 0.8 * hash(a, b, seed, 2));
                    if d < f1 {
                        f2 = f1;
                        f1 = d;
                    } else if d < f2 {
                        f2 = d;
                    }
                }
            }
            clamp01((f2 - f1) / 0.35)
        }
        "bricks" => {
            let k = (v * 3.0).floor();
            let fu = frac(u + fmod(k, 2.0) / 2.0);
            let fv = frac(v * 3.0);
            let d = js::min(js::min(fu, 1.0 - fu), js::min(fv, 1.0 - fv) / 3.0);
            clamp01((d - 0.02) / 0.04)
        }
        _ => wave(u),
    }
}

/// `height(pattern, u, v, {sharp, seed, image})`: the pattern's height 0…1 (picture white is high).
pub fn height(pattern: &str, u: f64, v: f64, sharp: f64, seed: i32, image: Option<&Picture>) -> f64 {
    let h = if pattern == "picture" {
        match image {
            Some(im) => sample_picture(im, u, v),
            None => 0.0,
        }
    } else {
        base_height(pattern, u, v, seed)
    };
    if sharp > 0.0 { clamp01((h - 0.5) / (1.0 - 0.95 * sharp) + 0.5) } else { clamp01(h) }
}

/// `edgeLengths(mesh)`: the mean and longest edge length.
pub fn edge_lengths(m: &Mesh) -> (f64, f64) {
    let mut sum = 0.0;
    let mut n = 0usize;
    let mut longest = 0.0_f64;
    for h in 0..m.nh {
        if m.he_dead(h as i32) || m.edge_of(h as i32) as usize != h {
            continue;
        }
        let a = m.half_edge_vertex(h as i32);
        let b = m.head(h as i32);
        let (pa, pb) = (m.pos(a), m.pos(b));
        let l = js::hypot3(pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]);
        sum += l;
        n += 1;
        if l > longest {
            longest = l;
        }
    }
    (if n > 0 { sum / n as f64 } else { 0.0 }, longest)
}

/// `[too coarse above size / a, subdivide to size / b]` for the patterns whose detail is finer than a copy.
fn fine(pattern: &str) -> [f64; 2] {
    match pattern {
        "picture" => [32.0, 64.0],
        "bricks" => [8.0, 12.0],
        "honeycomb" => [4.0, 8.0],
        _ => [2.0, 3.0],
    }
}

/// `coarseLimit(pattern, size)`: the mean edge length above which the mesh is too coarse for the pattern.
pub fn coarse_limit(pattern: &str, size: f64) -> f64 {
    size / fine(pattern)[0]
}

/// `levelsFor(longest, pattern, size, corners)`: levels of flat subdivision that make the mesh fine enough (1…8).
pub fn levels_for(longest: f64, pattern: &str, size: f64, corners: f64) -> i32 {
    let want = size / fine(pattern)[1];
    let mut l: i32 = if longest > want && want > 0.0 { (js::min(8.0, (longest / want).log2().ceil())) as i32 } else { 1 };
    while l > 1 && corners * 4.0_f64.powi(l - 1) > 150000.0 {
        l -= 1;
    }
    l.max(1)
}

/// `ballFace(dx, dy, dz, k, sgn, R)`: the ball lay's map to [X, Y] on the cube face the direction leaves through.
pub fn ball_face(dx: f64, dy: f64, dz: f64, k: usize, sgn: f64, r: f64) -> [f64; 2] {
    let d = [dx, dy, dz];
    let i = (k + 1) % 3;
    let j = (k + 2) % 3;
    let m = sgn * d[k];
    let q = (r * core::f64::consts::PI) / 4.0;
    [(4.0 / core::f64::consts::PI * (sgn * d[i] / m).jatan() + 1.0) * q, (4.0 / core::f64::consts::PI * (d[j] / m).jatan() + 1.0) * q]
}

pub struct BallPlan {
    pub c: [f64; 3],
    pub r: f64,
    pub size: f64,
    pub periods: f64,
    pub adjust: f64,
    pub far: bool,
}

/// `ballPlan(m, b, size)`: the middle, the mean radius, the whole count of periods across a face, the notes.
pub fn ball_plan(m: &Mesh, b: &Bounds, size: f64) -> BallPlan {
    let c = [0, 1, 2].map(|a| (b.min[a] + b.max[a]) / 2.0);
    let mut sum = 0.0;
    let mut n = 0usize;
    let mut lo = f64::INFINITY;
    let mut hi = 0.0_f64;
    for v in 0..m.nv {
        if m.vert_dead(v as i32) {
            continue;
        }
        let p = m.pos(v as i32);
        let r = js::hypot3(p[0] - c[0], p[1] - c[1], p[2] - c[2]);
        sum += r;
        n += 1;
        lo = js::min(lo, r);
        hi = js::max(hi, r);
    }
    let r = if n > 0 { sum / n as f64 } else { 0.0 };
    let side = [0, 1, 2].map(|a| b.max[a] - b.min[a]);
    let periods = js::max(1.0, js::round((r * core::f64::consts::PI) / 2.0 / size));
    let sz = (r * core::f64::consts::PI) / 2.0 / periods;
    let adjust = (sz / size - 1.0).abs();
    let smin = js::min(js::min(side[0], side[1]), side[2]);
    let smax = js::max(js::max(side[0], side[1]), side[2]);
    let far = smax > 1.5 * smin || (r > 0.0 && (hi - lo) / r > 0.25);
    BallPlan { c, r, size: sz, periods, adjust, far }
}

/// Metres per UV unit: the surface's area against the UVs' area (0 without UVs).
fn uv_scale(m: &Mesh, uv: &[f64]) -> f64 {
    let t = m.triangulate(true);
    let mut a3 = 0.0;
    let mut a2 = 0.0;
    for i in 0..t.n {
        let c0 = t.tri[i * 3] as usize;
        let c1 = t.tri[i * 3 + 1] as usize;
        let c2 = t.tri[i * 3 + 2] as usize;
        let pa = m.pos(m.half_edge_vertex(c0 as i32));
        let pb = m.pos(m.half_edge_vertex(c1 as i32));
        let pc = m.pos(m.half_edge_vertex(c2 as i32));
        let (ux, uy, uz) = (pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]);
        let (vx, vy, vz) = (pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]);
        a3 += js::hypot3(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
        a2 += ((uv[c1 * 2] - uv[c0 * 2]) * (uv[c2 * 2 + 1] - uv[c0 * 2 + 1])
            - (uv[c2 * 2] - uv[c0 * 2]) * (uv[c1 * 2 + 1] - uv[c0 * 2 + 1]))
            .abs();
    }
    if a2 > 0.0 { (a3 / a2).sqrt() } else { 0.0 }
}

pub struct BallInfo {
    pub adjust: f64,
    pub far: bool,
    pub periods: f64,
}

pub struct ReliefOut {
    pub mesh: Mesh,
    pub edge: f64,
    pub longest: f64,
    pub no_uv: bool,
    pub ball: Option<BallInfo>,
}

fn pnum(p: &Value, key: &str, d: f64) -> f64 {
    p.get(key).and_then(|x| x.as_f64()).unwrap_or(d)
}
fn pstr<'a>(p: &'a Value, key: &str, d: &'a str) -> &'a str {
    p.get(key).and_then(|x| x.as_str()).unwrap_or(d)
}

/// `relief(mesh, params, image)`: the mesh with the pattern raised from (or sunk into) its surface.
pub fn relief(mesh: &Mesh, p: &Value, image: Option<&Picture>) -> ReliefOut {
    let mut m = mesh.clone_mesh();
    let (edge, longest) = edge_lengths(&m);
    let mut out = ReliefOut { mesh: m.clone_mesh(), edge, longest, no_uv: false, ball: None };
    let pattern = pstr(p, "pattern", "knurl").to_string();
    let size = pnum(p, "size", 0.005);
    let depth = pnum(p, "depth", 0.0005);
    let sharp = pnum(p, "sharp", 0.0);
    let angle = pnum(p, "angle", 0.0);
    let lay = pstr(p, "lay", "box").to_string();
    let seed = pnum(p, "seed", 1.0) as i32;
    let Some(b) = m.bounds() else {
        out.mesh = m;
        return out;
    };
    if !(size > 0.0) || !(depth != 0.0) || (pattern == "picture" && image.is_none()) {
        out.mesh = m;
        return out;
    }
    let rad = (angle * core::f64::consts::PI) / 180.0;
    let cos = rad.jcos();
    let sin = rad.jsin();
    let mut sz = size;
    let at = |a: f64, c: f64, sz: f64, cos: f64, sin: f64| -> f64 {
        height(&pattern, (a * cos + c * sin) / sz, (c * cos - a * sin) / sz, sharp, seed, image)
    };
    let n = vertex_normals(&m, None);
    let mut hval = vec![0.0_f64; m.nv];
    if lay == "uv" {
        let uv_ref = m.attr_array("uv").map(|x| x.to_vec());
        let s = match &uv_ref {
            Some(uv) => uv_scale(&m, uv),
            None => 0.0,
        };
        if !(s > 0.0) {
            out.no_uv = true;
            out.mesh = m;
            return out;
        }
        let uv = uv_ref.unwrap_or_default();
        let mut count = vec![0i32; m.nv];
        for h in 0..m.nh {
            if m.he_dead(h as i32) {
                continue;
            }
            let v = m.half_edge_vertex(h as i32) as usize;
            let uu = uv.get(h * 2).copied().unwrap_or(0.0);
            let vv = uv.get(h * 2 + 1).copied().unwrap_or(0.0);
            hval[v] += at(uu * s, vv * s, sz, cos, sin);
            count[v] += 1;
        }
        for v in 0..m.nv {
            if count[v] != 0 {
                hval[v] /= f64::from(count[v]);
            }
        }
    } else if lay == "ball" {
        let bp = ball_plan(&m, &b, size);
        out.ball = Some(BallInfo { adjust: bp.adjust, far: bp.far, periods: bp.periods });
        if !(bp.r > 0.0) {
            out.mesh = m;
            return out;
        }
        sz = bp.size;
        for v in 0..m.nv {
            if m.vert_dead(v as i32) {
                continue;
            }
            let pv = m.pos(v as i32);
            let d = [pv[0] - bp.c[0], pv[1] - bp.c[1], pv[2] - bp.c[2]];
            let len = js::hypot3(d[0], d[1], d[2]);
            if !(len > 0.0) {
                continue;
            }
            let mut w = [0.0_f64; 6];
            let mut all = 0.0;
            for k in 0..3 {
                let c = d[k] / len;
                let a = c.jpow(8.0);
                if c > 0.0 {
                    w[k * 2] = a;
                } else {
                    w[k * 2 + 1] = a;
                }
                all += a;
            }
            let mut s = 0.0;
            let mut tot = 0.0;
            for f in 0..6 {
                if !(w[f] > 1e-3 * all) {
                    continue;
                }
                let xy = ball_face(d[0], d[1], d[2], f >> 1, if f & 1 != 0 { -1.0 } else { 1.0 }, bp.r);
                s += w[f] * at(xy[0], xy[1], sz, cos, sin);
                tot += w[f];
            }
            hval[v] = s / tot;
        }
    } else {
        let lo = b.min;
        let hi = b.max;
        for v in 0..m.nv {
            if m.vert_dead(v as i32) {
                continue;
            }
            let pv = m.pos(v as i32);
            let (x, y, z) = (pv[0], pv[1], pv[2]);
            let (nx, ny, nz) = (n[v * 3], n[v * 3 + 1], n[v * 3 + 2]);
            let (wx, wy, wz) = (nx.jpow(8.0), ny.jpow(8.0), nz.jpow(8.0));
            let all = wx + wy + wz;
            if !(all > 0.0) {
                continue;
            }
            let mut s = 0.0;
            if wx > 1e-3 * all {
                s += wx * at(if nx > 0.0 { y - lo[1] } else { hi[1] - y }, z - lo[2], sz, cos, sin);
            }
            if wy > 1e-3 * all {
                s += wy * at(if ny > 0.0 { hi[0] - x } else { x - lo[0] }, z - lo[2], sz, cos, sin);
            }
            if wz > 1e-3 * all {
                s += wz * at(x - lo[0], if nz > 0.0 { y - lo[1] } else { hi[1] - y }, sz, cos, sin);
            }
            hval[v] = s
                / ((if wx > 1e-3 * all { wx } else { 0.0 })
                    + (if wy > 1e-3 * all { wy } else { 0.0 })
                    + (if wz > 1e-3 * all { wz } else { 0.0 }));
        }
    }
    for v in 0..m.nv {
        if m.vert_dead(v as i32) {
            continue;
        }
        let d = depth * hval[v];
        let pv = m.pos(v as i32);
        m.set_pos(v as i32, pv[0] + n[v * 3] * d, pv[1] + n[v * 3 + 1] * d, pv[2] + n[v * 3 + 2] * d);
    }
    if m.has_attr("normal") {
        let _ = m.remove_attr("normal");
    }
    out.mesh = m;
    out
}
