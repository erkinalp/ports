//! channel-route.js (0.14 MW.151) — a round tunnel through a solid for a cable, between two points on its surface.
//! No DOM. All lengths in millimetres. A triangle is `[[x,y,z],[x,y,z],[x,y,z]]`, outward faces turn left.
//!
//! - [`route_channel`] = `routeChannel`: fill the solid into a cell grid (`cc_m3d::block_build::fill_grid`), give each
//!   inside cell its distance to the nearest triangle ([`depths`]), take the cells at least `diameter/2 + wall` deep as
//!   free, run A* over them with a price lower deeper in ([`find_way`]), straighten the ends along the surface normal
//!   ([`lead_in`]), smooth the way without leaving the free cells ([`relax`], [`unbend`]) and measure the finished line.
//!   Refusals: `bad`, `off-surface` (first/last), `no-entry`, `no-exit`, `no-way` (with the largest wall that would
//!   do), `too-tight` (with the radius reached).
//! - [`thin_path`] = `thinPath`: the first and last point and, between, points at least `least` apart.
//! - [`cut_channel`] = `cutChannel`: the tube (balls along the path and the convex hulls between neighbours) taken out
//!   of the solid through the manifold kernel (`cc_manifold`).
//!
//! Ported from `modelcraft-v0.16.0/app/channel-route.js`. The inner helpers keep the JS names in snake_case
//! (`depths`, `find_way`, `lead_in`, `cell_of`, `middle`, `depth_at`, `radius3`, `radii`, `floor_at`, `relax`,
//! `unbend`, `resample`, `point_at`, `arc_of`, `attempt`, `surface_nearest`, `nearest_on_surface`, `closest_on_tri`,
//! `volume_about`, `make_grid`, `to_manifold`).
//!
//! Spec gaps: `thin_path` with an empty path gives no points (the JS builds `[undefined, undefined]`); `cut_channel`
//! needs a manifold module in the JS (`cutChannel(M, ...)`), while here the kernel is `cc_manifold` directly and the
//! `Manifold.hull([a, b])` of the JS is the convex hull of the two balls' mesh points (`Manifold::hull_points`, the
//! same point set the reference hulls). The split test of `cut_channel` counts connected solids by nesting parity
//! (`solid_pieces`): manifold-3d's `decompose()` keeps a cavity with its enclosing solid, while `cc_manifold`'s
//! `decompose()` splits vertex-connected shells, so the kernel's own count would call an internal cavity a split. The
//! path and statistics of `route_channel` are the Node oracle's; the cut's triangulation is the kernel's own, so its
//! tests compare `removed`, closure and bounds rather than the triangle list.

use cc_m3d::block_build::{FillOpts, FillResult, fill_grid};
use cc_m3d::js;
use cc_m3d::omap::FxMap;
use cc_manifold::{Manifold, Mesh, Status};

/// `CHANNEL_MAX_CELLS`: the largest cell grid `make_grid` will ask `fillGrid` for.
pub const CHANNEL_MAX_CELLS: usize = 3_000_000;

/// A point in millimetres.
pub type P3 = [f64; 3];
/// A triangle `[[x,y,z],[x,y,z],[x,y,z]]`, outward faces turn left.
pub type Tri = [P3; 3];

/// `routeChannel`'s options: `{diameter, wall = 0, bend = 0, cells = 96}`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteOpts {
    pub diameter: f64,
    pub wall: f64,
    pub bend: f64,
    pub cells: f64,
}

impl RouteOpts {
    /// The options with the reference's defaults for `wall`, `bend` and `cells`.
    pub fn new(diameter: f64) -> Self {
        Self { diameter, wall: 0.0, bend: 0.0, cells: 96.0 }
    }
}

impl Default for RouteOpts {
    /// No diameter (`NaN`, so the call is refused as `bad`, as the JS `opts = {}` is).
    fn default() -> Self {
        Self { diameter: f64::NAN, wall: 0.0, bend: 0.0, cells: 96.0 }
    }
}

/// The figures `routeChannel` gives back: `{length, thinnestWall, tightestBend, cell}`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteStats {
    pub length: f64,
    pub thinnest_wall: f64,
    pub tightest_bend: f64,
    pub cell: f64,
}

/// `routeChannel`'s result: a path and its figures, or the refusal with its detail.
#[derive(Clone, Debug, PartialEq)]
pub enum RouteResult {
    /// `{ok:true, path, stats}`.
    Ok { path: Vec<P3>, stats: RouteStats },
    /// `{ok:false, code:'bad', detail:{}}`.
    Bad,
    /// `{ok:false, code:'off-surface', detail:{end, off, cell}}`; `off` is `None` when no triangle has area.
    OffSurface { end: &'static str, off: Option<f64>, cell: f64 },
    /// `{ok:false, code:'no-entry'|'no-exit'|'no-way', detail:{wall, cell}}`; `wall` is the largest wall that would
    /// do (`None` when even `wall = 0` has no way).
    NoWay { code: &'static str, wall: Option<f64>, cell: f64 },
    /// `{ok:false, code:'too-tight', detail:{radius, cell}}`.
    TooTight { radius: f64, cell: f64 },
}

/// `cutChannel`'s result: the cut solid and its removed volume, or `not-solid`, `split` or `nothing`.
#[derive(Clone, Debug, PartialEq)]
pub enum CutResult {
    Ok { tris: Vec<Tri>, removed: f64 },
    NotSolid,
    Split,
    Nothing,
}

// ---------------------------------------------------------------- vector helpers

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul(a: P3, s: f64) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dist(a: P3, b: P3) -> f64 {
    js::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

fn unit(a: P3) -> P3 {
    let l = js::hypot3(a[0], a[1], a[2]);
    if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 0.0] }
}

/// `Math.min(...xs)`; empty is `Infinity`, NaN propagates.
fn min_all(xs: &[f64]) -> f64 {
    let mut m = f64::INFINITY;
    for &x in xs {
        m = js::min(m, x);
    }
    m
}

fn volume_about(tris: &[Tri], o: P3) -> f64 {
    let mut v = 0.0;
    for [p, q, r] in tris {
        let a = sub(*p, o);
        let b = sub(*q, o);
        let c = sub(*r, o);
        v += dot(a, cross(b, c)) / 6.0;
    }
    v
}

/// The point of triangle `abc` nearest to `p` (by the region `p` falls in).
fn closest_on_tri(p: P3, a: P3, b: P3, c: P3) -> P3 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, mul(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, mul(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let s = va + vb + vc;
    if !(s > 0.0) {
        return a;
    }
    add(a, add(mul(ab, vb / s), mul(ac, vc / s)))
}

struct SurfacePoint {
    d: f64,
    point: P3,
    normal: P3,
}

fn nearest_on_surface(tris: &[Tri], p: P3) -> Option<SurfacePoint> {
    let mut best = f64::INFINITY;
    let mut point: Option<P3> = None;
    let mut tri: Option<Tri> = None;
    for t in tris {
        let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        if !(dot(n, n) > 0.0) {
            continue;
        }
        let q = closest_on_tri(p, t[0], t[1], t[2]);
        let d = (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]) + (q[2] - p[2]) * (q[2] - p[2]);
        if d < best {
            best = d;
            point = Some(q);
            tri = Some(*t);
        }
    }
    match (point, tri) {
        (Some(point), Some(t)) => Some(SurfacePoint { d: best.sqrt(), point, normal: unit(cross(sub(t[1], t[0]), sub(t[2], t[0]))) }),
        _ => None,
    }
}

struct SurfaceNearest {
    d: Vec<f64>,
    #[allow(dead_code)]
    at: Vec<Option<P3>>,
}

/// The nearest surface point of each of `pts` (triangles skipped by their box when they cannot be nearer than `guess`).
fn surface_nearest(tris: &[Tri], pts: &[P3], guess: &[f64]) -> SurfaceNearest {
    let mut best = guess.to_vec();
    let mut at: Vec<Option<P3>> = vec![None; pts.len()];
    for t in tris {
        let lo = [0, 1, 2].map(|k| js::min(js::min(t[0][k], t[1][k]), t[2][k]));
        let hi = [0, 1, 2].map(|k| js::max(js::max(t[0][k], t[1][k]), t[2][k]));
        for i in 0..pts.len() {
            let p = pts[i];
            let r = best[i];
            if p[0] < lo[0] - r || p[0] > hi[0] + r || p[1] < lo[1] - r || p[1] > hi[1] + r || p[2] < lo[2] - r || p[2] > hi[2] + r {
                continue;
            }
            let q = closest_on_tri(p, t[0], t[1], t[2]);
            let d = dist(p, q);
            if d <= best[i] {
                best[i] = d;
                at[i] = Some(q);
            }
        }
    }
    SurfaceNearest { d: best, at }
}

// ---------------------------------------------------------------- grid and depth

struct Grid {
    nx: usize,
    ny: usize,
    nz: usize,
    origin: P3,
    cell: f64,
    inside: Vec<u8>,
}

fn make_grid(tris: &[Tri], diameter: f64, cells: f64) -> Option<Grid> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in tris {
        for p in t {
            for a in 0..3 {
                if p[a] < lo[a] {
                    lo[a] = p[a];
                }
                if p[a] > hi[a] {
                    hi[a] = p[a];
                }
            }
        }
    }
    let ext = [0, 1, 2].map(|a| hi[a] - lo[a]);
    let across = js::max(8.0, js::min(198.0, cells.floor()));
    let ext_max = js::max(js::max(ext[0], ext[1]), ext[2]);
    let mut cell = js::max(ext_max / across, diameter / 4.0);
    let count = |cell: f64| -> f64 {
        let mut n = 1.0f64;
        for &e in &ext {
            n *= js::max(1.0, (e / cell - 1e-9).ceil());
        }
        n
    };
    while count(cell) > CHANNEL_MAX_CELLS as f64 {
        cell *= 1.05;
    }
    let origin = [0, 1, 2].map(|a| {
        let n = js::max(1.0, (ext[a] / cell - 1e-9).ceil());
        lo[a] - (n * cell - ext[a]) / 2.0
    });
    let opts = FillOpts { cell: Some([cell, cell, cell]), origin: Some(origin) };
    match fill_grid(tris, &opts) {
        FillResult::Grid(g) => Some(Grid { nx: g.nx, ny: g.ny, nz: g.nz, origin, cell, inside: g.bits }),
        _ => None,
    }
}

/// Depth of every cell middle below the surface, in mm (negative outside, near the surface). The cells a triangle
/// passes by are measured to it; then two passes hand each inside cell its neighbours' triangles and keep the
/// nearest, so the depth is the true distance to a triangle and not a count of grid steps.
fn depths(g: &Grid, tris: &[Tri]) -> Vec<f64> {
    let (nx, ny, nz) = (g.nx, g.ny, g.nz);
    let n = nx * ny * nz;
    let dim = [nx, ny, nz];
    let mut far = vec![f64::INFINITY; n];
    let mut by: Vec<i32> = vec![-1; n];
    let offer = |far: &mut Vec<f64>, by: &mut Vec<i32>, c: usize, x: i64, y: i64, z: i64, t: usize| {
        let p = [g.origin[0] + (x as f64 + 0.5) * g.cell, g.origin[1] + (y as f64 + 0.5) * g.cell, g.origin[2] + (z as f64 + 0.5) * g.cell];
        let tt = &tris[t];
        let d = dist(p, closest_on_tri(p, tt[0], tt[1], tt[2]));
        if d < far[c] {
            far[c] = d;
            by[c] = t as i32;
        }
    };
    let at = |k: usize, val: f64| -> f64 { ((val - g.origin[k]) / g.cell - 0.5).floor() };
    let dim_f = [dim[0] as f64, dim[1] as f64, dim[2] as f64];
    for (t, tri) in tris.iter().enumerate() {
        let [a, b, c] = *tri;
        let nr = cross(sub(b, a), sub(c, a));
        let l = js::hypot3(nr[0], nr[1], nr[2]);
        if !(l > 0.0) {
            continue;
        }
        let w = if nr[0].abs() > nr[1].abs() {
            if nr[0].abs() > nr[2].abs() { 0 } else { 2 }
        } else if nr[1].abs() > nr[2].abs() {
            1
        } else {
            2
        };
        let u = (w + 1) % 3;
        let v = (w + 2) % 3;
        let min_c = |k: usize| js::min(js::min(a[k], b[k]), c[k]);
        let max_c = |k: usize| js::max(js::max(a[k], b[k]), c[k]);
        let range = |k: usize| -> (f64, f64) { (js::max(0.0, at(k, min_c(k)) - 1.0), js::min(dim_f[k] - 1.0, at(k, max_c(k)) + 2.0)) };
        let (u0, u1) = range(u);
        let (v0, v1) = range(v);
        let (w0, w1) = range(w);
        if !(u0 <= u1) || !(v0 <= v1) {
            continue;
        }
        let reach = 1.5 * g.cell * l / nr[w].abs();
        let mut i = [0i64; 3];
        for av in u0 as i64..=u1 as i64 {
            for bv in v0 as i64..=v1 as i64 {
                let on = a[w]
                    - (nr[u] * (g.origin[u] + (av as f64 + 0.5) * g.cell - a[u])
                        + nr[v] * (g.origin[v] + (bv as f64 + 0.5) * g.cell - a[v]))
                        / nr[w];
                let lo_e = js::max(w0, at(w, on - reach));
                let hi_e = js::min(w1, at(w, on + reach) + 1.0);
                if !(lo_e <= hi_e) {
                    continue;
                }
                for ev in lo_e as i64..=hi_e as i64 {
                    i[u] = av;
                    i[v] = bv;
                    i[w] = ev;
                    let cidx = (i[0] + nx as i64 * (i[1] + ny as i64 * i[2])) as usize;
                    if cidx < n {
                        offer(&mut far, &mut by, cidx, i[0], i[1], i[2], t);
                    }
                }
            }
        }
    }
    let mut back: Vec<[i64; 3]> = Vec::new();
    for k in -1..=0i64 {
        for j in -1..=1i64 {
            for i in -1..=1i64 {
                if k == 0 && (j > 0 || (j == 0 && i >= 0)) {
                    continue;
                }
                back.push([i, j, k]);
            }
        }
    }
    for dir in [1i64, -1, 1, -1] {
        for s in 0..n {
            let c = if dir > 0 { s } else { n - 1 - s };
            if g.inside[c] == 0 {
                continue;
            }
            let x = (c % nx) as i64;
            let y = ((c / nx) % ny) as i64;
            let z = (c / (nx * ny)) as i64;
            for &[i, j, k] in &back {
                let av = x + dir * i;
                let bv = y + dir * j;
                let ev = z + dir * k;
                if av < 0 || bv < 0 || ev < 0 || av >= nx as i64 || bv >= ny as i64 || ev >= nz as i64 {
                    continue;
                }
                let t = by[(av as usize) + nx * ((bv as usize) + ny * (ev as usize))];
                if t >= 0 && t != by[c] {
                    offer(&mut far, &mut by, c, x, y, z, t as usize);
                }
            }
        }
    }
    for c in 0..n {
        if far[c] == f64::INFINITY {
            far[c] = if g.inside[c] != 0 { 0.0 } else { g.cell / 2.0 };
        }
        if g.inside[c] == 0 {
            far[c] = -far[c];
        }
    }
    far
}

fn cell_of(g: &Grid, p: P3) -> Option<usize> {
    let mut i = [0usize; 3];
    let dims = [g.nx, g.ny, g.nz];
    for a in 0..3 {
        let v = ((p[a] - g.origin[a]) / g.cell).floor();
        if !(v >= 0.0 && v < dims[a] as f64) {
            return None;
        }
        i[a] = v as usize;
    }
    Some(i[0] + g.nx * (i[1] + g.ny * i[2]))
}

fn middle(g: &Grid, c: usize) -> P3 {
    [
        g.origin[0] + ((c % g.nx) as f64 + 0.5) * g.cell,
        g.origin[1] + (((c / g.nx) % g.ny) as f64 + 0.5) * g.cell,
        g.origin[2] + ((c / (g.nx * g.ny)) as f64 + 0.5) * g.cell,
    ]
}

/// Depth anywhere, between the eight cell middles round the point.
fn depth_at(g: &Grid, depth: &[f64], p: P3) -> f64 {
    let f = [0, 1, 2].map(|a| (p[a] - g.origin[a]) / g.cell - 0.5);
    let i = f.map(f64::floor);
    let t = [f[0] - i[0], f[1] - i[1], f[2] - i[2]];
    let dims = [g.nx, g.ny, g.nz];
    let mut sum = 0.0;
    for q in 0..8usize {
        let x = i[0] + (q & 1) as f64;
        let y = i[1] + ((q >> 1) & 1) as f64;
        let z = i[2] + ((q >> 2) & 1) as f64;
        let v = if x.is_nan() || y.is_nan() || z.is_nan() {
            f64::NAN
        } else if x < 0.0 || y < 0.0 || z < 0.0 || x >= dims[0] as f64 || y >= dims[1] as f64 || z >= dims[2] as f64 {
            -g.cell / 2.0
        } else {
            depth[x as usize + g.nx * (y as usize + g.ny * z as usize)]
        };
        let wx = if q & 1 != 0 { t[0] } else { 1.0 - t[0] };
        let wy = if q & 2 != 0 { t[1] } else { 1.0 - t[1] };
        let wz = if q & 4 != 0 { t[2] } else { 1.0 - t[2] };
        sum += v * wx * wy * wz;
    }
    sum
}

/// Walk in from a surface point against the normal until a free cell.
fn lead_in(g: &Grid, depth: &[f64], point: P3, inward: P3, need: f64) -> Option<usize> {
    let far = js::max(3.0 * need, 4.0 * g.cell);
    let mut s = g.cell / 2.0;
    while s <= far + 1e-9 {
        let c = cell_of(g, add(point, mul(inward, s)));
        let filled = c.is_some_and(|c| g.inside[c] != 0);
        if filled {
            if let Some(c) = c {
                if depth[c] >= need - 1e-9 {
                    return Some(c);
                }
            }
        } else if s > 2.0 * g.cell {
            return None;
        }
        s += g.cell / 4.0;
    }
    None
}

// ---------------------------------------------------------------- the way

/// A binary min-heap of `(key, val)` pairs, exactly the JS `keys`/`vals` push/pop so ties break the same way.
fn heap_push(keys: &mut Vec<f64>, vals: &mut Vec<u32>, key: f64, val: u32) {
    let mut i = keys.len();
    keys.push(key);
    vals.push(val);
    while i > 0 {
        let u = (i - 1) >> 1;
        if keys[u] <= key {
            break;
        }
        keys[i] = keys[u];
        vals[i] = vals[u];
        i = u;
    }
    keys[i] = key;
    vals[i] = val;
}

fn heap_pop(keys: &mut Vec<f64>, vals: &mut Vec<u32>) -> u32 {
    let top = vals[0];
    let key = keys.pop().unwrap_or(f64::NAN);
    let val = vals.pop().unwrap_or(0);
    let len = keys.len();
    if len > 0 {
        let mut i = 0;
        loop {
            let mut c = 2 * i + 1;
            if c >= len {
                break;
            }
            if c + 1 < len && keys[c + 1] < keys[c] {
                c += 1;
            }
            if keys[c] >= key {
                break;
            }
            keys[i] = keys[c];
            vals[i] = vals[c];
            i = c;
        }
        keys[i] = key;
        vals[i] = val;
    }
    top
}

/// A* over the free cells, 26 neighbours; a step costs its length × (1 + need / depth).
fn find_way(g: &Grid, depth: &[f64], from: usize, to: usize, need: f64) -> Option<Vec<usize>> {
    let (nx, ny, nz) = (g.nx, g.ny, g.nz);
    let n = nx * ny * nz;
    let mut cost = vec![f64::INFINITY; n];
    let mut came: Vec<i32> = vec![-1; n];
    let mut done = vec![false; n];
    let mut keys: Vec<f64> = Vec::new();
    let mut vals: Vec<u32> = Vec::new();
    let end = middle(g, to);
    cost[from] = 0.0;
    heap_push(&mut keys, &mut vals, dist(middle(g, from), end), from as u32);
    while !keys.is_empty() {
        let c = heap_pop(&mut keys, &mut vals) as usize;
        if done[c] {
            continue;
        }
        done[c] = true;
        if c == to {
            let mut way = Vec::new();
            let mut q = to as i64;
            while q >= 0 {
                way.push(q as usize);
                q = came[q as usize] as i64;
            }
            way.reverse();
            return Some(way);
        }
        let x = (c % nx) as i64;
        let y = ((c / nx) % ny) as i64;
        let z = (c / (nx * ny)) as i64;
        for k in -1..=1i64 {
            for j in -1..=1i64 {
                for i in -1..=1i64 {
                    let a = x + i;
                    let b = y + j;
                    let e = z + k;
                    if (i == 0 && j == 0 && k == 0) || a < 0 || b < 0 || e < 0 || a >= nx as i64 || b >= ny as i64 || e >= nz as i64 {
                        continue;
                    }
                    let q = (a as usize) + nx * ((b as usize) + ny * (e as usize));
                    if done[q] || depth[q] < need - 1e-9 {
                        continue;
                    }
                    let v = cost[c] + js::hypot3(i as f64, j as f64, k as f64) * g.cell * (1.0 + need / depth[q]);
                    if v < cost[q] {
                        cost[q] = v;
                        came[q] = c as i32;
                        let h = js::hypot3(
                            a as f64 * g.cell + g.origin[0] + g.cell / 2.0 - end[0],
                            b as f64 * g.cell + g.origin[1] + g.cell / 2.0 - end[1],
                            e as f64 * g.cell + g.origin[2] + g.cell / 2.0 - end[2],
                        );
                        heap_push(&mut keys, &mut vals, v + h, q as u32);
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- the line

fn arc_of(pts: &[P3]) -> Vec<f64> {
    let mut s = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        s[i] = s[i - 1] + dist(pts[i - 1], pts[i]);
    }
    s
}

fn point_at(pts: &[P3], s: &[f64], at: f64) -> P3 {
    let mut lo = 0usize;
    let mut hi = pts.len().saturating_sub(1);
    while hi > lo + 1 {
        let m = (lo + hi) >> 1;
        if s[m] <= at {
            lo = m;
        } else {
            hi = m;
        }
    }
    let len = s[hi] - s[lo];
    let t = if len > 0.0 { js::max(0.0, js::min(1.0, (at - s[lo]) / len)) } else { 0.0 };
    add(pts[lo], mul(sub(pts[hi], pts[lo]), t))
}

fn resample(pts: &[P3], step: f64) -> Vec<P3> {
    if pts.is_empty() {
        return Vec::new();
    }
    let s = arc_of(pts);
    let total = s[pts.len() - 1];
    let n = js::max(2.0, (total / step).ceil());
    let n = if n.is_finite() && n > 0.0 { n as usize } else { 2 };
    let mut out = Vec::with_capacity(n + 1);
    out.push(pts[0]);
    for i in 1..n {
        out.push(point_at(pts, &s, (total * i as f64) / n as f64));
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// The radius of the circle through three points (`Infinity` when they are in line).
fn radius3(a: P3, b: P3, c: P3) -> f64 {
    let ab = dist(a, b);
    let bc = dist(b, c);
    let ca = dist(c, a);
    let n = cross(sub(b, a), sub(c, a));
    let area2 = js::hypot3(n[0], n[1], n[2]);
    let m = js::max(ab, bc);
    if !(area2 > 1e-12 * (m * m)) {
        return if dot(sub(b, a), sub(c, b)) >= 0.0 { f64::INFINITY } else { 0.0 };
    }
    (ab * bc * ca) / (2.0 * area2)
}

/// Radius at every sample, by three points `bend/2` of line apart (less near the ends, never under three cells).
fn radii(pts: &[P3], bend: f64, cell: f64) -> Vec<f64> {
    let s = arc_of(pts);
    let total = s[pts.len() - 1];
    let half = js::max(bend, 6.0 * cell) / 2.0;
    let least = js::min(half, 3.0 * cell);
    pts.iter()
        .enumerate()
        .map(|(i, p)| {
            let h = js::max(least, js::min(half, js::min(s[i], total - s[i])));
            if s[i] < h - 1e-9 || total - s[i] < h - 1e-9 {
                return f64::INFINITY;
            }
            radius3(point_at(pts, &s, s[i] - h), *p, point_at(pts, &s, s[i] + h))
        })
        .collect()
}

/// The depth a sample must keep: the free depth in the middle, less in the lead-ins, never more than it has.
fn floor_at(need: f64, end_arc: f64, have: f64) -> f64 {
    js::min(need, js::min(0.6 * end_arc, have))
}

/// Take the staircase out: each sample moves toward the middle of its two neighbours without leaving its depth.
fn relax(g: &Grid, depth: &[f64], pts: &mut [P3], need: f64, rounds: usize) {
    let s = arc_of(pts);
    let total = s[pts.len() - 1];
    let mut at: Vec<f64> = pts.iter().map(|p| depth_at(g, depth, *p)).collect();
    for r in 0..rounds {
        let len = pts.len();
        if len < 2 {
            continue;
        }
        for q in 1..len - 1 {
            let i = if r % 2 == 1 { len - 1 - q } else { q };
            let p = pts[i];
            let a = pts[i - 1];
            let b = pts[i + 1];
            let c = [
                p[0] + 0.8 * ((a[0] + b[0]) / 2.0 - p[0]),
                p[1] + 0.8 * ((a[1] + b[1]) / 2.0 - p[1]),
                p[2] + 0.8 * ((a[2] + b[2]) / 2.0 - p[2]),
            ];
            let d = depth_at(g, depth, c);
            if d >= floor_at(need, js::min(s[i], total - s[i]), at[i]) - 1e-9 {
                pts[i] = c;
                at[i] = d;
            }
        }
    }
}

struct End {
    point: P3,
    inward: P3,
}

/// Round the bends: control points `h` apart, each moved to where the line bends least there, kept at its depth.
/// The first two and last two stay, so the line leaves each face straight. `near(arc)` limits which move.
fn unbend(
    g: &Grid,
    depth: &[f64],
    pts: &[P3],
    ends: &[End; 2],
    need: f64,
    h: f64,
    step: f64,
    rounds: usize,
    near: &dyn Fn(f64) -> bool,
) -> Vec<P3> {
    let mut c = resample(pts, h);
    let n = c.len().saturating_sub(1);
    if n < 4 {
        return pts.to_vec();
    }
    let seg = arc_of(&c)[n] / n as f64;
    c[1] = add(ends[0].point, mul(ends[0].inward, seg));
    c[n - 1] = add(ends[1].point, mul(ends[1].inward, seg));
    let s = arc_of(&c);
    let total = s[n];
    let mut at: Vec<f64> = c.iter().map(|p| depth_at(g, depth, *p)).collect();
    let moves: Vec<bool> = (0..c.len()).map(|i| i > 1 && i < n - 1 && near(s[i])).collect();
    for r in 0..rounds {
        let mut most = 0.0f64;
        for q in 2..n - 1 {
            let i = if r % 2 == 1 { n - q } else { q };
            if !moves[i] {
                continue;
            }
            let p = c[i];
            let mut t = [0.0f64; 3];
            for k in 0..3 {
                t[k] = (4.0 * (c[i - 1][k] + c[i + 1][k]) - (c[i - 2][k] + c[i + 2][k])) / 6.0;
            }
            let low = floor_at(need, js::min(s[i], total - s[i]), at[i]) - 1e-9;
            for f in [1.4, 0.6, 0.15] {
                let m: P3 = [p[0] + f * (t[0] - p[0]), p[1] + f * (t[1] - p[1]), p[2] + f * (t[2] - p[2])];
                let d = depth_at(g, depth, m);
                if d >= low {
                    most = js::max(most, dist(p, m));
                    c[i] = m;
                    at[i] = d;
                    break;
                }
            }
        }
        if most < 1e-4 * seg {
            break;
        }
    }
    // a curve through the control points (Catmull-Rom; the points are evenly spaced), then even samples along it
    let mut fine = vec![c[0]];
    let parts = js::max(2.0, (seg / step).ceil() * 2.0);
    let parts = if parts.is_finite() && parts > 0.0 { parts as usize } else { 2 };
    for i in 0..n {
        let p0 = c[if i == 0 { 0 } else { i - 1 }];
        let p1 = c[i];
        let p2 = c[i + 1];
        let p3 = c[if i + 2 > n { n } else { i + 2 }];
        for j in 1..=parts {
            let u = j as f64 / parts as f64;
            let u2 = u * u;
            let u3 = u2 * u;
            let mut pt = [0.0f64; 3];
            for k in 0..3 {
                pt[k] = 0.5
                    * (2.0 * p1[k]
                        + (p2[k] - p0[k]) * u
                        + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * u2
                        + (3.0 * p1[k] - p0[k] - 3.0 * p2[k] + p3[k]) * u3);
            }
            fine.push(pt);
        }
    }
    resample(&fine, step)
}

struct Attempt {
    way: Option<Vec<usize>>,
    code: &'static str,
}

/// The ends and the free way for one wall; used for the answer and for finding which wall would do.
fn attempt(g: &Grid, depth: &[f64], ends: &[End; 2], need: f64) -> Attempt {
    let Some(a) = lead_in(g, depth, ends[0].point, ends[0].inward, need) else {
        return Attempt { way: None, code: "no-entry" };
    };
    let Some(b) = lead_in(g, depth, ends[1].point, ends[1].inward, need) else {
        return Attempt { way: None, code: "no-exit" };
    };
    let way = find_way(g, depth, a, b, need);
    let code = if way.is_some() { "ok" } else { "no-way" };
    Attempt { way, code }
}

fn behind(p: P3, e: &End, stub: f64, cell: f64) -> bool {
    let v = sub(p, e.point);
    dot(v, e.inward) <= stub && dist(p, e.point) < 2.0 * stub + cell
}

/// `routeChannel(tris, entry, exit, {diameter, wall, bend, cells})`: the tunnel's path through the solid and its
/// figures, or the refusal. Millimetres; `cells` is the grid resolution across (default 96).
pub fn route_channel(tris: &[Tri], entry: P3, exit: P3, opts: &RouteOpts) -> RouteResult {
    let RouteOpts { diameter, wall, bend, cells } = *opts;
    let finite = |p: P3| p.iter().all(|x| x.is_finite());
    if tris.is_empty()
        || !(diameter > 0.0)
        || !(wall >= 0.0)
        || !(bend >= 0.0)
        || !(diameter + wall + bend).is_finite()
        || !finite(entry)
        || !finite(exit)
    {
        return RouteResult::Bad;
    }
    let Some(g) = make_grid(tris, diameter, cells) else {
        return RouteResult::Bad;
    };
    let outward = if volume_about(tris, tris[0][0]) >= 0.0 { 1.0 } else { -1.0 };
    let mut ends: Vec<End> = Vec::new();
    for (i, p) in [entry, exit].into_iter().enumerate() {
        let near = nearest_on_surface(tris, p);
        let end = if i == 1 { "last" } else { "first" };
        let ok = match &near {
            Some(n) => n.d <= 2.0 * g.cell,
            None => false,
        };
        if !ok {
            return RouteResult::OffSurface { end, off: near.as_ref().map(|n| n.d), cell: g.cell };
        }
        if let Some(n) = near {
            ends.push(End { point: n.point, inward: mul(n.normal, -outward) });
        }
    }
    let ends: [End; 2] = match ends.try_into() {
        Ok(e) => e,
        Err(_) => return RouteResult::Bad,
    };
    let depth = depths(&g, tris);
    let need = diameter / 2.0 + wall;
    let first = attempt(&g, &depth, &ends, need);
    if first.way.is_none() {
        // which wall would do: between none and the one asked for, six halvings
        let none = attempt(&g, &depth, &ends, diameter / 2.0);
        if none.way.is_none() {
            return RouteResult::NoWay { code: none.code, wall: None, cell: g.cell };
        }
        let mut lo = 0.0f64;
        let mut hi = wall;
        for _ in 0..6 {
            let m = (lo + hi) / 2.0;
            if attempt(&g, &depth, &ends, diameter / 2.0 + m).way.is_some() {
                lo = m;
            } else {
                hi = m;
            }
        }
        return RouteResult::NoWay { code: "no-way", wall: Some(lo), cell: g.cell };
    }

    // the line: in at the first end, through the cells, out at the last; then smoothed
    let step = g.cell / 2.0;
    let stub = js::min(diameter / 2.0, need);
    let mut rough: Vec<P3> = vec![ends[0].point, add(ends[0].point, mul(ends[0].inward, stub))];
    if let Some(way) = &first.way {
        for &c in way {
            rough.push(middle(&g, c));
        }
    }
    rough.push(add(ends[1].point, mul(ends[1].inward, stub)));
    rough.push(ends[1].point);
    let rlen = rough.len();
    let kept: Vec<P3> = rough
        .iter()
        .enumerate()
        .filter(|&(i, p)| i < 2 || i >= rlen - 2 || (!behind(*p, &ends[0], stub, g.cell) && !behind(*p, &ends[1], stub, g.cell)))
        .map(|(_, p)| *p)
        .collect();
    let mut pts = resample(&kept, step);
    for _ in 0..3 {
        relax(&g, &depth, &mut pts, need, 15);
        pts = resample(&pts, step);
    }

    // round it: aim a little over the bend asked for (and over two diameters, so it is never needlessly sharp)
    let aim = js::max(1.05 * bend, 2.0 * diameter);
    let mut rad = radii(&pts, bend, g.cell);
    let mut best_pts = pts.clone();
    let mut best_worst = min_all(&rad);
    let mut pass = 0i32;
    while pass < 6 {
        let check = radii(&best_pts, aim, g.cell);
        if !(min_all(&check) < aim) {
            break;
        }
        let s = arc_of(&pts);
        let want = radii(&pts, aim, g.cell);
        let tight: Vec<f64> = s.iter().enumerate().filter_map(|(i, v)| if want[i] < aim { Some(*v) } else { None }).collect();
        if tight.is_empty() {
            break;
        }
        let reach = aim * (1.0 + pass as f64 / 2.0); // near the tight places first; wider each time
        let h = js::max(step, js::min(aim / if pass < 3 { 4.0 } else { 6.0 }, need));
        let near = |v: f64| pass > 3 || tight.iter().any(|t| (t - v).abs() <= reach);
        pts = unbend(&g, &depth, &pts, &ends, need, h, step, 3000, &near);
        rad = radii(&pts, bend, g.cell);
        let worst = min_all(&rad);
        if worst >= js::min(bend, best_worst) {
            best_pts = pts.clone();
            best_worst = worst;
        }
        pass += 1;
    }
    pts = best_pts;
    let worst = best_worst;
    if worst < bend - 1e-9 {
        return RouteResult::TooTight { radius: worst, cell: g.cell };
    }

    // the figures, from the finished line; the wall leaves out the lead-ins (a wall's depth of line in from each end)
    let s = arc_of(&pts);
    let length = s[s.len() - 1];
    let mut from = 0usize;
    let mut to = pts.len() - 1;
    while from < to && (s[from] < need || depth_at(&g, &depth, pts[from]) < need - 1e-9) {
        from += 1;
    }
    while to > from && (length - s[to] < need || depth_at(&g, &depth, pts[to]) < need - 1e-9) {
        to -= 1;
    }
    let mid: Vec<P3> = pts[from..=to].to_vec();
    let guess: Vec<f64> = mid.iter().map(|p| js::max(depth_at(&g, &depth, *p), 0.0) + 2.0 * g.cell).collect();
    let clear = surface_nearest(tris, &mid, &guess).d;
    RouteResult::Ok {
        path: pts,
        stats: RouteStats { length, thinnest_wall: min_all(&clear) - diameter / 2.0, tightest_bend: worst, cell: g.cell },
    }
}

/// Keep the first and last point and, between, points at least `least` apart.
pub fn thin_path(path: &[P3], least: f64) -> Vec<P3> {
    if path.is_empty() {
        return Vec::new();
    }
    let last = path[path.len() - 1];
    let mut out = vec![path[0]];
    for i in 1..path.len().saturating_sub(1) {
        let prev = out[out.len() - 1];
        if dist(prev, path[i]) >= least && dist(path[i], last) >= least {
            out.push(path[i]);
        }
    }
    out.push(last);
    out
}

// ---------------------------------------------------------------- the cut

fn to_manifold(tris: &[Tri], o: P3) -> Option<Manifold> {
    let mut key: FxMap<String, u32> = FxMap::default();
    let mut verts: Vec<f32> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut kbuf = String::new();
    let mut vid = |p: P3, verts: &mut Vec<f32>| -> u32 {
        let q = sub(p, o);
        kbuf.clear();
        for (i, x) in q.iter().enumerate() {
            if i > 0 {
                kbuf.push(',');
            }
            js::push_num(&mut kbuf, js::round(x * 1e4));
        }
        if let Some(&i) = key.get(&kbuf) {
            return i;
        }
        let i = u32::try_from(verts.len() / 3).unwrap_or(u32::MAX);
        key.insert(kbuf.clone(), i);
        verts.extend(q.iter().map(|&x| x as f32));
        i
    };
    for t in tris {
        let a = vid(t[0], &mut verts);
        let b = vid(t[1], &mut verts);
        let c = vid(t[2], &mut verts);
        if a != b && b != c && a != c {
            idx.extend_from_slice(&[a, b, c]);
        }
    }
    if idx.is_empty() {
        return None;
    }
    let mut mesh = Mesh::new(3, verts, idx);
    mesh.merge();
    let man = Manifold::from_mesh(&mesh).ok()?;
    if man.status() != Status::NoError || man.is_empty() {
        return None;
    }
    Some(man)
}

/// `Manifold.hull([a, b])`: the convex hull of the two manifolds' points.
fn hull_two(a: &Manifold, b: &Manifold) -> Manifold {
    let mut pts: Vec<P3> = Vec::new();
    for m in [a, b] {
        let g = m.get_mesh();
        let np = usize::try_from(g.num_prop).unwrap_or(3).max(1);
        let nv = g.vert_properties.len() / np;
        for i in 0..nv {
            let base = i * np;
            let v = |k: usize| -> f64 {
                match g.vert_properties.get(base + k) {
                    Some(x) => f64::from(*x),
                    None => f64::NAN,
                }
            };
            pts.push([v(0), v(1), v(2)]);
        }
    }
    Manifold::hull_points(&pts)
}

// ---------------------------------------------------------------- solid pieces

/// One shell of a manifold's mesh as triangles (positions only).
fn shell_tris(m: &Manifold) -> Vec<Tri> {
    let g = m.get_mesh();
    let np = usize::try_from(g.num_prop).unwrap_or(3).max(1);
    let pt = |i: u32| -> P3 {
        let ix = i as usize;
        let v = |k: usize| -> f64 {
            match g.vert_properties.get(ix * np + k) {
                Some(x) => f64::from(*x),
                None => f64::NAN,
            }
        };
        [v(0), v(1), v(2)]
    };
    g.tri_verts.as_chunks::<3>().0.iter().map(|&[a, b, c]| [pt(a), pt(b), pt(c)]).collect()
}

/// Whether the point `p` is inside the closed shell `tris`, by an odd number of ray crossings (the direction is not
/// parallel to any axis, so a box's faces and edges are not grazed).
fn inside_shell(tris: &[Tri], p: P3) -> bool {
    let dir = [1.0f64, 1.732_050_807_568_877_2, 2.236_067_977_499_79];
    let mut hits = 0u64;
    for t in tris {
        let e1 = sub(t[1], t[0]);
        let e2 = sub(t[2], t[0]);
        let h = cross(dir, e2);
        let a = dot(e1, h);
        if a.abs() < 1e-12 {
            continue;
        }
        let f = 1.0 / a;
        let s = sub(p, t[0]);
        let u = f * dot(s, h);
        if u < 0.0 || u > 1.0 {
            continue;
        }
        let q = cross(s, e1);
        let v = f * dot(dir, q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let tt = f * dot(e2, q);
        if tt > 1e-12 {
            hits += 1;
        }
    }
    hits % 2 == 1
}

/// The number of connected solids of `m`: a shell with an even number of enclosing shells bounds a solid, one with an
/// odd number is a cavity of that solid (and its own cavities are counted by the same rule). The JS `decompose()`
/// groups a solid with its cavities into one piece; `cc_manifold::Manifold::decompose` splits vertex-connected shells,
/// so the ports counts the solids here (see the module's spec gaps).
fn solid_pieces(m: &Manifold) -> usize {
    let shells = m.decompose();
    if shells.len() <= 1 {
        return shells.len();
    }
    let tris: Vec<Vec<Tri>> = shells.iter().map(shell_tris).collect();
    let rep: Vec<P3> = tris.iter().map(|ts| ts.first().map(|t| t[0]).unwrap_or([f64::NAN; 3])).collect();
    let mut count = 0usize;
    for (i, point) in rep.iter().enumerate() {
        let mut depth = 0usize;
        for (j, shell) in tris.iter().enumerate() {
            if i != j && inside_shell(shell, *point) {
                depth += 1;
            }
        }
        if depth % 2 == 0 {
            count += 1;
        }
    }
    count
}

/// `cutChannel(M, tris, path, diameter)`: the tube along `path` taken out of the solid at `diameter`
/// (`{ok:true, tris, removed}` or `not-solid`/`split`/`nothing`). The ends run 1 mm past the surface.
pub fn cut_channel(tris: &[Tri], path: &[P3], diameter: f64) -> CutResult {
    if path.len() < 2 || !(diameter > 0.0) {
        return CutResult::Nothing;
    }
    let r = diameter / 2.0;
    let mut line = thin_path(path, diameter / 3.0);
    // each end 1 mm on past the surface, so the hole breaks cleanly through
    let first = add(line[0], mul(unit(sub(path[0], path[1])), 1.0));
    line.insert(0, first);
    let last_pt = line[line.len() - 1];
    let extra = add(last_pt, mul(unit(sub(path[path.len() - 1], path[path.len() - 2])), 1.0));
    line.push(extra);
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in tris {
        for p in t {
            for k in 0..3 {
                if p[k] < lo[k] {
                    lo[k] = p[k];
                }
                if p[k] > hi[k] {
                    hi[k] = p[k];
                }
            }
        }
    }
    let o = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
    let Some(body) = to_manifold(tris, o) else {
        return CutResult::NotSolid;
    };
    let ball = Manifold::sphere(r, 16);
    let balls: Vec<Manifold> = line.iter().map(|p| ball.translate(sub(*p, o))).collect();
    let mut parts: Vec<Manifold> = Vec::new();
    for i in 0..balls.len().saturating_sub(1) {
        parts.push(hull_two(&balls[i], &balls[i + 1]));
    }
    let tube = Manifold::union(&parts);
    let left = body.subtract(&tube);
    if left.is_empty() {
        return CutResult::Nothing;
    }
    if solid_pieces(&left) != 1 {
        return CutResult::Split;
    }
    let mesh = left.get_mesh();
    let np = usize::try_from(mesh.num_prop).unwrap_or(3).max(1);
    let grid = |v: f64, k: usize| -> f64 { js::round((o[k] + v) * 1e3) / 1e3 };
    let p_at = |i: u32| -> P3 {
        let ix = i as usize;
        let get = |k: usize| -> f64 {
            match mesh.vert_properties.get(ix * np + k) {
                Some(v) => f64::from(*v),
                None => f64::NAN,
            }
        };
        [grid(get(0), 0), grid(get(1), 1), grid(get(2), 2)]
    };
    let same = |p: P3, q: P3| p[0] == q[0] && p[1] == q[1] && p[2] == q[2];
    let mut out: Vec<Tri> = Vec::new();
    for chunk in mesh.tri_verts.as_chunks::<3>().0 {
        let a = p_at(chunk[0]);
        let b = p_at(chunk[1]);
        let c = p_at(chunk[2]);
        if !same(a, b) && !same(b, c) && !same(a, c) {
            out.push([a, b, c]);
        }
    }
    let removed = volume_about(tris, o).abs() - volume_about(&out, o).abs();
    if !(removed > 0.0) {
        return CutResult::Nothing;
    }
    CutResult::Ok { tris: out, removed }
}
