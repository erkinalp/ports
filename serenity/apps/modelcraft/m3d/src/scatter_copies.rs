//! scatter-copies.js (0.13 MW.116; 0.16 MW.1146) — where copies of an object stand over some faces or a ground
//! shape, and how each one is turned and sized. No DOM, no three.js; the window is `scatter-copies-dialog.js`.
//! Every list of numbers comes from a seeded generator (mulberry of scale-each.js), so the same seed and the same
//! input always give the same places in the same order. Ported from `modelcraft-v0.16.0/app/scatter-copies.js`.
//!
//! Points are `{p: [x, y, z], n: [x, y, z]}` (a sunflower's point also carries `k`); matrices are 4 × 4, 16
//! numbers, column by column (the translation in 12–14, as vec.js).
//!
//!   [`area_of_faces`] `areaOfFaces(tris)` → the triangles kept (degenerate ones dropped), their normals and areas,
//!                  the total area, the area-weighted centre and normal, and the frame `[u, v]` of that normal
//!   [`area_of_shape`] `areaOfShape({kind, r | w, h, origin})` → a circle (inscribed 128-gon) or a rectangle on the
//!                  ground plane about the origin
//!   [`scatter_random`] `scatterRandom(area, {count | perArea, minDist, seed, thick})` → `{points, unplaced}`
//!   [`scatter_sunflower`] `scatterSunflower(area, {count, spacing})` → point `k` (0 first) at
//!                  `k × GOLDEN_ANGLE`, `spacing × √k`
//!   [`scatter_spiral`] `scatterSpiral(area, {turns, r0, r1, step, rise})` → straight distance `step` between
//!                  neighbours, dropped onto the faces when `rise` is 0, lifted along the normal otherwise
//!   [`vary`]       `vary(points, {sizeMin, sizeMax, turnMax, tiltMax, ramp, upright, seed, pattern})` → one matrix
//!                  per point (its second stream: places do not move)
//!   [`pick_weighted`] `pickWeighted(n, weights, seed)` → which thing each of `n` copies is
//!   [`tufts`]      `tufts(points, {tuft, radius, seed})` → each place becomes `tuft` copies: the first on the
//!                  place, the others inside `radius` in its plane (0.16 MW.1146)
//!   [`pattern_at`] `patternAt(p, size, seed)` → 0…1, a smooth seeded pattern with patches about `size` wide
//!   [`count_for`]  `countFor(area, opts)` → the number of copies a random layout asks for
//!
//! Too many copies (above [`MAX_POINTS`]) are refused with the code `too-many` and the `count` / `max` the JS
//! attaches to its `ScatterError`. The other refusal codes are `no-area`, `bad-shape`, `bad-patch`, `bad-spacing`,
//! `bad-spiral`, `bad-tuft-radius`, `bad-size` and `bad-weights`; each function returns
//! `Result<_, ScatterError>` where the JS throws.
//!
//! Spec gaps: the JS reads `area.tris[lo]` / `area.normals[...]` and a cell of its grid without checking (a
//! hand-built `Area` with empty or mismatched lists would make it throw a TypeError); here [`Area`] is built by
//! [`area_of_faces`] / [`area_of_shape`], and a hand-built one with empty or mismatched lists is refused as
//! `no-area`, and a non-finite drop probe is `None`. The options are the typed structs below (no JS
//! string-to-number coercion), and NaN or infinite inputs are not in the oracle.

use std::collections::HashMap;

use crate::js as v8;
use crate::jsmath::JsMath;

/// A point in three dimensions: metres, Z up.
pub type Vec3 = [f64; 3];

/// The most copies a layout may hold (the JS `MAX_POINTS`).
pub const MAX_POINTS: usize = 20_000;
/// The golden angle in degrees (the JS `GOLDEN_ANGLE`).
pub const GOLDEN_ANGLE: f64 = 137.50776405003785;

const PI: f64 = core::f64::consts::PI;

/// A refusal (`ScatterError` of the JS): `code`, and for `too-many` the asked-for `count` and the `max`.
#[derive(Clone, Debug, PartialEq)]
pub struct ScatterError {
    pub code: &'static str,
    pub count: Option<f64>,
    pub max: Option<f64>,
}

impl ScatterError {
    fn new(code: &'static str) -> Self {
        Self { code, count: None, max: None }
    }
    fn too_many(count: f64) -> Self {
        Self { code: "too-many", count: Some(count), max: Some(MAX_POINTS as f64) }
    }
}

impl core::fmt::Display for ScatterError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.code)
    }
}
impl std::error::Error for ScatterError {}

fn no_area() -> ScatterError {
    ScatterError::new("no-area")
}

// ---------------------------------------------------------------- JS number helpers

/// `x | 0` (ToInt32): NaN / ±∞ → 0, truncate toward zero, wrap to 32 signed bits.
fn to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    let m = t.rem_euclid(4_294_967_296.0);
    let v = if m >= 2_147_483_648.0 { m - 4_294_967_296.0 } else { m };
    v as i32
}

/// `((Number(seed) | 0) ^ salt) >>> 0`.
fn mix_seed(seed: f64, salt: u32) -> u32 {
    (to_i32(seed) as u32) ^ salt
}

/// `mulberry(seed)` from scale-each.js: the crate's mulberry32 ([`crate::textures::rng`]) seeded as `(Number(seed)
/// | 0) >>> 0`.
fn mulberry(seed: f64) -> impl FnMut() -> f64 {
    crate::textures::rng(to_i32(seed) as u32)
}

fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot3(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len3(a: Vec3) -> f64 {
    v8::hypot3(a[0], a[1], a[2])
}
fn unit3(a: Vec3) -> Vec3 {
    let l = len3(a);
    if l > 1e-300 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 1.0] }
}
fn clamp01(x: f64) -> f64 {
    v8::min(1.0, v8::max(0.0, x))
}

/// Two axes standing square to `n`: `u` level with the ground (when `n` is not vertical), `v = n × u`.
pub fn frame_of(n: Vec3) -> (Vec3, Vec3) {
    let n = unit3(n);
    let u = if n[2].abs() > 0.9999 { [1.0, 0.0, 0.0] } else { unit3(cross3([0.0, 0.0, 1.0], n)) };
    (u, cross3(n, u))
}

// ---------------------------------------------------------------- areas

/// The area a scatter runs over (`areaOfFaces` / `areaOfShape`): the kept triangles, each one's unit normal and
/// area, their total, the area-weighted centre and normal, and the frame `[u, v]` of that normal.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub tris: Vec<[Vec3; 3]>,
    pub normals: Vec<Vec3>,
    pub areas: Vec<f64>,
    pub total: f64,
    pub centre: Vec3,
    pub normal: Vec3,
    pub frame: (Vec3, Vec3),
}

/// A hand-built area must hold the same number of triangles, normals and areas, at least one.
fn area_ok(area: &Area) -> Result<(), ScatterError> {
    let n = area.tris.len();
    if n == 0 || area.areas.len() != n || area.normals.len() != n {
        return Err(no_area());
    }
    Ok(())
}

/// `areaOfFaces(tris)`: every triangle with area above `1e-12` is kept; the rest are skipped. No kept triangle
/// is the refusal `no-area`.
pub fn area_of_faces(tris: &[[Vec3; 3]]) -> Result<Area, ScatterError> {
    let mut kept: Vec<[Vec3; 3]> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut areas: Vec<f64> = Vec::new();
    let mut total = 0.0;
    let mut c = [0.0, 0.0, 0.0];
    let mut nsum = [0.0, 0.0, 0.0];
    for tr in tris {
        let x = cross3(sub3(tr[1], tr[0]), sub3(tr[2], tr[0]));
        let a = len3(x) / 2.0;
        if !(a > 1e-12) {
            continue;
        }
        kept.push(*tr);
        areas.push(a);
        normals.push(unit3(x));
        total += a;
        for i in 0..3 {
            nsum[i] += x[i] / 2.0;
            c[i] += (a * (tr[0][i] + tr[1][i] + tr[2][i])) / 3.0;
        }
    }
    if kept.is_empty() {
        return Err(no_area());
    }
    let centre = [c[0] / total, c[1] / total, c[2] / total];
    let normal = if len3(nsum) > 1e-9 * total { unit3(nsum) } else { [0.0, 0.0, 1.0] };
    let frame = frame_of(normal);
    Ok(Area { tris: kept, normals, areas, total, centre, normal, frame })
}

/// The kind of ground shape (`circle` or `rect`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeKind {
    Circle { r: f64 },
    Rect { w: f64, h: f64 },
}

/// A ground shape about `origin` ([`Vec3`], default 0,0,0): a circle or a rectangle (`w` along x, `h` along y,
/// origin in the middle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub origin: Option<Vec3>,
}

impl Shape {
    pub fn circle(r: f64) -> Self {
        Self { kind: ShapeKind::Circle { r }, origin: None }
    }
    pub fn rect(w: f64, h: f64) -> Self {
        Self { kind: ShapeKind::Rect { w, h }, origin: None }
    }
    pub fn with_origin(mut self, origin: Vec3) -> Self {
        self.origin = Some(origin);
        self
    }
}

/// `areaOfShape(shape)`: a circle is an inscribed 128-gon on the ground plane about the origin; a rect is two
/// triangles. A non-positive radius or width/height is the refusal `bad-shape`.
pub fn area_of_shape(shape: &Shape) -> Result<Area, ScatterError> {
    let o = shape.origin.unwrap_or([0.0, 0.0, 0.0]);
    match shape.kind {
        ShapeKind::Circle { r } => {
            if !(r > 0.0) {
                return Err(ScatterError::new("bad-shape"));
            }
            const N: usize = 128;
            let mut p = Vec::with_capacity(N);
            for i in 0..N {
                let a = (2.0 * PI * i as f64) / N as f64;
                p.push([o[0] + r * a.jcos(), o[1] + r * a.jsin(), o[2]]);
            }
            let mut tris = Vec::with_capacity(N);
            for i in 0..N {
                tris.push([o, p[i], p[(i + 1) % N]]);
            }
            area_of_faces(&tris)
        }
        ShapeKind::Rect { w, h } => {
            let w = w / 2.0;
            let h = h / 2.0;
            if !(w > 0.0 && h > 0.0) {
                return Err(ScatterError::new("bad-shape"));
            }
            let q = [[o[0] + -w, o[1] + -h, o[2]], [o[0] + w, o[1] + -h, o[2]], [o[0] + w, o[1] + h, o[2]], [o[0] + -w, o[1] + h, o[2]]];
            area_of_faces(&[[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        }
    }
}

// ---------------------------------------------------------------- the pattern

/// `hash3(x, y, z, seed)`: the 32-bit integer mix to a unit float (the core of `noise3`).
fn hash3(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    let h = to_i32(x * 374_761_393.0 + y * 668_265_263.0 + z * 1_274_126_177.0 + seed * 1_442_695_041.0);
    let mut t = (h as u32) ^ ((h as u32) >> 13);
    t = t.wrapping_mul(1_274_126_177);
    let u = t ^ (t >> 16);
    f64::from(u) / 4_294_967_295.0
}

/// `noise3(x, y, z, seed)`: the smooth seeded value noise (`-1…1`).
fn noise3(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    let xi = x.floor();
    let yi = y.floor();
    let zi = z.floor();
    let xf = x - xi;
    let yf = y - yi;
    let zf = z - zi;
    let sm = |t: f64| t * t * (3.0 - 2.0 * t);
    let u = sm(xf);
    let v = sm(yf);
    let w = sm(zf);
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let c = |dx: f64, dy: f64, dz: f64| hash3(xi + dx, yi + dy, zi + dz, seed);
    let low = l(l(c(0.0, 0.0, 0.0), c(1.0, 0.0, 0.0), u), l(c(0.0, 1.0, 0.0), c(1.0, 1.0, 0.0), u), v);
    let high = l(l(c(0.0, 0.0, 1.0), c(1.0, 0.0, 1.0), u), l(c(0.0, 1.0, 1.0), c(1.0, 1.0, 1.0), u), v);
    2.0 * l(low, high, w) - 1.0
}

/// `patternAt(p, size, seed)`: the pattern's value 0…1 at point `p`, with patches about `size` wide; stretched so
/// small and large values both occur. A non-positive `size` is the refusal `bad-patch`.
pub fn pattern_at(p: Vec3, size: f64, seed: f64) -> Result<f64, ScatterError> {
    if !(size > 0.0) {
        return Err(ScatterError::new("bad-patch"));
    }
    let sd = (to_i32(seed) % 100_003) as f64 + 1.0;
    let v = 0.5 + 0.9 * noise3(p[0] / size + 0.37, p[1] / size + 0.61, p[2] / size + 0.13, sd);
    Ok(v8::min(1.0, v8::max(0.0, v)))
}

// ---------------------------------------------------------------- counting and options

fn check_count(n: f64) -> Result<(), ScatterError> {
    if !(n <= MAX_POINTS as f64) {
        return Err(ScatterError::too_many(n));
    }
    Ok(())
}

/// `count | perArea`: the number of copies a layout asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CountOpts {
    pub count: Option<f64>,
    pub per_area: Option<f64>,
}

/// `Math.max(0, Math.floor(Number(count)) || 0)`.
fn count_or_zero(count: Option<f64>) -> f64 {
    let f = count.unwrap_or(f64::NAN).floor();
    let v = if v8::truthy(f) { f } else { 0.0 };
    v8::max(0.0, v)
}

/// `countFor(area, opts)`: an explicit `count` (a number) wins; else `perArea × area.total` rounded.
pub fn count_for(area: &Area, opts: &CountOpts) -> f64 {
    if opts.count.is_some() {
        return count_or_zero(opts.count);
    }
    let per_area = v8::or(opts.per_area.unwrap_or(f64::NAN), 0.0);
    v8::max(0.0, v8::round(per_area * area.total))
}

/// The thickness mask of `scatterRandom`: a tried place is kept with the chance
/// `1 - strength × (1 - pattern there)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thick {
    pub size: f64,
    pub strength: f64,
}

/// `scatterRandom`'s options.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RandomOpts {
    pub count: Option<f64>,
    pub per_area: Option<f64>,
    pub min_dist: Option<f64>,
    pub seed: Option<f64>,
    pub thick: Option<Thick>,
}

/// `scatterSunflower`'s options.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SunflowerOpts {
    pub count: Option<f64>,
    pub spacing: Option<f64>,
}

/// `scatterSpiral`'s options.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpiralOpts {
    pub turns: Option<f64>,
    pub r0: Option<f64>,
    pub r1: Option<f64>,
    pub step: Option<f64>,
    pub rise: Option<f64>,
}

/// `tufts`'s options.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TuftsOpts {
    pub tuft: Option<f64>,
    pub radius: Option<f64>,
    pub seed: Option<f64>,
}

/// The pattern across the area in `vary`: size, turn and tilt each follow patches of their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    pub size: f64,
    pub strength: f64,
}

/// `vary`'s options.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VaryOpts {
    pub size_min: Option<f64>,
    pub size_max: Option<f64>,
    pub turn_max: Option<f64>,
    pub tilt_max: Option<f64>,
    pub ramp: Option<f64>,
    pub upright: bool,
    pub seed: Option<f64>,
    pub pattern: Option<Pattern>,
}

/// One place: its point `p`, the face normal `n`, and (a sunflower's place) its index `k`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub p: Vec3,
    pub n: Vec3,
    pub k: Option<u32>,
}

/// The places a scatter found and how many it could not place.
#[derive(Clone, Debug, PartialEq)]
pub struct Scattered {
    pub points: Vec<Point>,
    pub unplaced: usize,
}

// ---------------------------------------------------------------- dropping onto faces

struct ProjTri {
    pts: [Vec3; 3],
    idx: usize,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

/// `dropper(area)`: plane positions (x, y in the area's frame about its centre) dropped onto the faces along the
/// area's normal; `None` when it misses.
struct Dropper {
    proj: Vec<ProjTri>,
    normals: Vec<Vec3>,
    frame: (Vec3, Vec3),
    centre: Vec3,
    normal: Vec3,
    g: usize,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    cw: f64,
    ch: f64,
    cells: Vec<Vec<usize>>,
}

impl Dropper {
    fn ci(&self, x: f64, y: f64) -> (usize, usize) {
        let g1 = (self.g - 1) as f64;
        let i = v8::min(g1, v8::max(0.0, ((x - self.x0) / self.cw).floor()));
        let j = v8::min(g1, v8::max(0.0, ((y - self.y0) / self.ch).floor()));
        (i as usize, j as usize)
    }

    fn drop_at(&self, x: f64, y: f64) -> Option<Point> {
        if self.proj.is_empty() {
            return None;
        }
        if x < self.x0 - 1e-9 || x > self.x1 + 1e-9 || y < self.y0 - 1e-9 || y > self.y1 + 1e-9 {
            return None;
        }
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let (i, j) = self.ci(x, y);
        let cell = self.cells.get(j * self.g + i)?;
        let mut best: Option<usize> = None;
        let mut bh = f64::INFINITY;
        for &idx in cell {
            let t = self.proj.get(idx)?;
            let a = t.pts[0];
            let b = t.pts[1];
            let c = t.pts[2];
            let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if d.abs() < 1e-18 {
                continue; // standing on edge, along the normal
            }
            let w0 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / d;
            let w1 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / d;
            let w2 = 1.0 - w0 - w1;
            let e = -1e-9;
            if w0 < e || w1 < e || w2 < e {
                continue;
            }
            let h = w0 * a[2] + w1 * b[2] + w2 * c[2];
            if h.abs() < bh.abs() {
                bh = h;
                best = Some(t.idx);
            }
        }
        let best = best?;
        let n = *self.normals.get(best)?;
        let (u, v) = self.frame;
        let c = self.centre;
        let nn = self.normal;
        let p = [c[0] + u[0] * x + v[0] * y + nn[0] * bh, c[1] + u[1] * x + v[1] * y + nn[1] * bh, c[2] + u[2] * x + v[2] * y + nn[2] * bh];
        Some(Point { p, n, k: None })
    }
}

fn dropper(area: &Area) -> Result<Dropper, ScatterError> {
    area_ok(area)?;
    let (u, v) = area.frame;
    let n = area.normal;
    let c = area.centre;
    let mut proj = Vec::with_capacity(area.tris.len());
    for (idx, t) in area.tris.iter().enumerate() {
        let mut pts = [[0.0; 3]; 3];
        for j in 0..3 {
            let d = sub3(t[j], c);
            pts[j] = [dot3(d, u), dot3(d, v), dot3(d, n)];
        }
        let x0 = v8::min(pts[0][0], v8::min(pts[1][0], pts[2][0]));
        let x1 = v8::max(pts[0][0], v8::max(pts[1][0], pts[2][0]));
        let y0 = v8::min(pts[0][1], v8::min(pts[1][1], pts[2][1]));
        let y1 = v8::max(pts[0][1], v8::max(pts[1][1], pts[2][1]));
        proj.push(ProjTri { pts, idx, x0, x1, y0, y1 });
    }
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for t in &proj {
        x0 = v8::min(x0, t.x0);
        x1 = v8::max(x1, t.x1);
        y0 = v8::min(y0, t.y0);
        y1 = v8::max(y1, t.y1);
    }
    let g_f = v8::max(1.0, v8::min(128.0, (proj.len() as f64).sqrt().ceil()));
    let g = g_f as usize;
    let cw = v8::or((x1 - x0) / g_f, 1.0);
    let ch = v8::or((y1 - y0) / g_f, 1.0);
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); g * g];
    let mut d = Dropper {
        proj: Vec::new(),
        normals: Vec::new(),
        frame: (u, v),
        centre: c,
        normal: n,
        g,
        x0,
        x1,
        y0,
        y1,
        cw,
        ch,
        cells: Vec::new(),
    };
    for (ti, t) in proj.iter().enumerate() {
        let (a, b) = d.ci(t.x0, t.y0);
        let (e, f) = d.ci(t.x1, t.y1);
        for i in a..=e {
            for j in b..=f {
                if let Some(cell) = cells.get_mut(j * g + i) {
                    cell.push(ti);
                }
            }
        }
    }
    d.proj = proj;
    d.cells = cells;
    d.normals = area.normals.clone();
    Ok(d)
}

// ---------------------------------------------------------------- the scatters

fn cell_of(p: Vec3, min_dist: f64) -> (i64, i64, i64) {
    ((p[0] / min_dist).floor() as i64, (p[1] / min_dist).floor() as i64, (p[2] / min_dist).floor() as i64)
}

fn near(grid: &HashMap<(i64, i64, i64), Vec<Vec3>>, p: Vec3, min_dist: f64, md2: f64) -> bool {
    let (i, j, k) = cell_of(p, min_dist);
    for a in -1i64..=1 {
        for b in -1i64..=1 {
            for c in -1i64..=1 {
                if let Some(l) = grid.get(&(i + a, j + b, k + c)) {
                    for q in l {
                        let d0 = q[0] - p[0];
                        let d1 = q[1] - p[1];
                        let d2 = q[2] - p[2];
                        if d0 * d0 + d1 * d1 + d2 * d2 < md2 {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// `scatterRandom(area, {count | perArea, minDist, seed, thick})`: seeded places across the faces, each with a
/// minimum spacing when `minDist` is given, kept by the pattern when `thick` is given.
pub fn scatter_random(area: &Area, opts: &RandomOpts) -> Result<Scattered, ScatterError> {
    let count = count_for(area, &CountOpts { count: opts.count, per_area: opts.per_area });
    check_count(count)?;
    area_ok(area)?;
    let seed = opts.seed.unwrap_or(1.0);
    let mut rnd = mulberry(seed);
    let mut cum = Vec::with_capacity(area.areas.len());
    let mut s = 0.0;
    for &a in &area.areas {
        s += a;
        cum.push(s);
    }
    let md = opts.min_dist.unwrap_or(f64::NAN);
    let min_dist = if md > 0.0 { md } else { 0.0 };
    let md2 = min_dist * min_dist;
    let mut grid: HashMap<(i64, i64, i64), Vec<Vec3>> = HashMap::new();
    let th = opts.thick.filter(|t| t.strength > 0.0);
    if let Some(t) = th {
        if !(t.size > 0.0) {
            return Err(ScatterError::new("bad-patch"));
        }
    }
    let mut keep_rnd = th.map(|_| crate::textures::rng(mix_seed(seed, 0x1b87_3593)));
    let max_tries: u32 = if th.is_some() {
        500
    } else if min_dist > 0.0 {
        30
    } else {
        1
    };
    let mut points: Vec<Point> = Vec::new();
    let mut unplaced: usize = 0;
    let count_len = count as usize;
    for _ in 0..count_len {
        let mut got: Option<Point> = None;
        let mut tries = 0u32;
        while tries < max_tries && got.is_none() {
            tries += 1;
            let x = rnd() * s;
            let r1 = rnd();
            let r2 = rnd();
            let mut lo = 0usize;
            let mut hi = cum.len() - 1;
            while lo < hi {
                let mid = (lo + hi) >> 1;
                if cum[mid] > x {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            let t = area.tris.get(lo).ok_or_else(no_area)?;
            let q = r1.sqrt();
            let w0 = 1.0 - q;
            let w1 = q * (1.0 - r2);
            let w2 = q * r2;
            let p = [
                w0 * t[0][0] + w1 * t[1][0] + w2 * t[2][0],
                w0 * t[0][1] + w1 * t[1][1] + w2 * t[2][1],
                w0 * t[0][2] + w1 * t[1][2] + w2 * t[2][2],
            ];
            if let Some(tk) = th {
                let pat = pattern_at(p, tk.size, f64::from(mix_seed(seed, 0x2545_f491)))?;
                let threshold = 1.0 - v8::min(1.0, tk.strength) * (1.0 - pat);
                let keep = match keep_rnd.as_mut() {
                    Some(r) => r(),
                    None => 0.0,
                };
                if keep >= threshold {
                    continue;
                }
            }
            if min_dist > 0.0 && near(&grid, p, min_dist, md2) {
                continue;
            }
            let n = *area.normals.get(lo).ok_or_else(no_area)?;
            got = Some(Point { p, n, k: None });
        }
        match got {
            None => unplaced += 1,
            Some(pt) => {
                points.push(pt);
                if min_dist > 0.0 {
                    grid.entry(cell_of(pt.p, min_dist)).or_default().push(pt.p);
                }
            }
        }
    }
    Ok(Scattered { points, unplaced })
}

/// `scatterSunflower(area, {count, spacing})`: point `k` (0 first) at `k × GOLDEN_ANGLE`, `spacing × √k`,
/// dropped onto the faces; each point carries its `k`.
pub fn scatter_sunflower(area: &Area, opts: &SunflowerOpts) -> Result<Scattered, ScatterError> {
    let count = count_or_zero(opts.count);
    let spacing = opts.spacing.unwrap_or(f64::NAN);
    check_count(count)?;
    if !(spacing > 0.0) {
        return Err(ScatterError::new("bad-spacing"));
    }
    let drop = dropper(area)?;
    let mut points: Vec<Point> = Vec::new();
    let mut unplaced: usize = 0;
    for k in 0..count as usize {
        let a = (k as f64 * GOLDEN_ANGLE * PI) / 180.0;
        let r = spacing * (k as f64).sqrt();
        match drop.drop_at(r * a.jcos(), r * a.jsin()) {
            Some(mut pt) => {
                pt.k = Some(k as u32);
                points.push(pt);
            }
            None => unplaced += 1,
        }
    }
    Ok(Scattered { points, unplaced })
}

#[allow(clippy::too_many_arguments)]
fn spiral_emit(
    area: &Area,
    drop: Option<&Dropper>,
    points: &mut Vec<Point>,
    unplaced: &mut usize,
    th: f64,
    q: [f64; 2],
    rise: f64,
    too_many_count: f64,
) -> Result<(), ScatterError> {
    if points.len() + *unplaced >= MAX_POINTS {
        return Err(ScatterError::too_many(too_many_count));
    }
    match drop {
        Some(d) => match d.drop_at(q[0], q[1]) {
            Some(pt) => points.push(pt),
            None => *unplaced += 1,
        },
        None => {
            let z = (rise * th) / (2.0 * PI);
            let (u, v) = area.frame;
            let n = area.normal;
            let c = area.centre;
            let p = [
                c[0] + u[0] * q[0] + v[0] * q[1] + n[0] * z,
                c[1] + u[1] * q[0] + v[1] * q[1] + n[1] * z,
                c[2] + u[2] * q[0] + v[2] * q[1] + n[2] * z,
            ];
            points.push(Point { p, n, k: None });
        }
    }
    Ok(())
}

/// `scatterSpiral(area, {turns, r0, r1, step, rise})`: neighbours stand `step` apart (found by halving); with
/// `rise` 0 the points drop onto the faces, otherwise they ride up the normal by `rise × turns`.
pub fn scatter_spiral(area: &Area, opts: &SpiralOpts) -> Result<Scattered, ScatterError> {
    let turns = opts.turns.unwrap_or(f64::NAN);
    let r0 = v8::or(opts.r0.unwrap_or(f64::NAN), 0.0);
    let r1 = opts.r1.unwrap_or(f64::NAN);
    let step = opts.step.unwrap_or(f64::NAN);
    let rise = v8::or(opts.rise.unwrap_or(f64::NAN), 0.0);
    if !(turns > 0.0) || !(r1 >= 0.0) || !(step > 0.0) || r0 < 0.0 {
        return Err(ScatterError::new("bad-spiral"));
    }
    let t_total = turns * 2.0 * PI;
    let r_at = |th: f64| r0 + ((r1 - r0) * th) / t_total;
    let xy = |th: f64| {
        let r = r_at(th);
        [r * th.jcos(), r * th.jsin()]
    };
    let drop = if rise == 0.0 { Some(dropper(area)?) } else { None };
    let mut points: Vec<Point> = Vec::new();
    let mut unplaced: usize = 0;
    let mut th = 0.0;
    let mut last = xy(0.0);
    let too_many_count = (t_total * (r0 + r1) / 2.0 / step).ceil();
    spiral_emit(area, drop.as_ref(), &mut points, &mut unplaced, 0.0, last, rise, too_many_count)?;
    // the next point is where the straight distance from the last one is `step` (found by halving)
    while th < t_total {
        let last_q = last;
        let far = |t: f64| {
            let q = xy(t);
            v8::hypot2(q[0] - last_q[0], q[1] - last_q[1])
        };
        let mut hi = th + 1e-9;
        let mut grew = 0u32;
        while far(hi.min(t_total)) < step && hi < t_total {
            hi = th + (hi - th) * 2.0 + 1e-6;
            grew += 1;
            if grew > 200 {
                break;
            }
        }
        if hi >= t_total && far(t_total) < step {
            break;
        }
        let mut lo = th;
        hi = hi.min(t_total);
        for _ in 0..50 {
            let mid = (lo + hi) / 2.0;
            if far(mid) < step {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        th = hi;
        last = xy(th);
        spiral_emit(area, drop.as_ref(), &mut points, &mut unplaced, th, last, rise, too_many_count)?;
    }
    Ok(Scattered { points, unplaced })
}

/// `tufts(points, {tuft, radius, seed})`: each place becomes `tuft` copies — the first on the place, the others at
/// seeded spots inside `radius` in the place's own plane, spread evenly over the disc. A stream of its own: the
/// places do not move. A spot may fall past the edge of the faces by up to `radius`.
pub fn tufts(points: &[Point], opts: &TuftsOpts) -> Result<Vec<Point>, ScatterError> {
    let k = v8::max(1.0, {
        let f = opts.tuft.unwrap_or(f64::NAN).floor();
        if v8::truthy(f) { f } else { 1.0 }
    });
    let radius = opts.radius.unwrap_or(f64::NAN);
    check_count(points.len() as f64 * k)?;
    if k == 1.0 {
        return Ok(points.to_vec());
    }
    if !(radius > 0.0) {
        return Err(ScatterError::new("bad-tuft-radius"));
    }
    let seed = opts.seed.unwrap_or(1.0);
    let mut rnd = crate::textures::rng(mix_seed(seed, 0x3c6e_f372));
    let mut out: Vec<Point> = Vec::new();
    let k_usize = k as usize;
    for q in points {
        out.push(*q);
        let (u, v) = frame_of(q.n);
        for _ in 1..k_usize {
            let d = radius * rnd().sqrt();
            let a = rnd() * 2.0 * PI;
            let c = d * a.jcos();
            let s = d * a.jsin();
            let p = [q.p[0] + u[0] * c + v[0] * s, q.p[1] + u[1] * c + v[1] * s, q.p[2] + u[2] * c + v[2] * s];
            out.push(Point { p, n: q.n, k: None });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- vary

/// Rodrigues rotation about unit `a`, 3 × 3 rows.
fn rot_about(a: Vec3, ang: f64) -> [[f64; 3]; 3] {
    let c = ang.jcos();
    let s = ang.jsin();
    let t = 1.0 - c;
    let x = a[0];
    let y = a[1];
    let z = a[2];
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]
}

fn mv(m: &[[f64; 3]; 3], p: Vec3) -> Vec3 {
    [dot3(m[0], p), dot3(m[1], p), dot3(m[2], p)]
}

/// `vary(points, {sizeMin, sizeMax, turnMax, tiltMax, ramp, upright, seed, pattern})`: one 4 × 4 matrix (column by
/// column) per point, with Z on the point's normal (or up when `upright`), turned about it, tilted, and scaled.
/// Four numbers per point are always drawn, so changing one setting leaves the others as they were.
pub fn vary(points: &[Point], opts: &VaryOpts) -> Result<Vec<[f64; 16]>, ScatterError> {
    let s_min = opts.size_min.unwrap_or(1.0);
    let s_max = opts.size_max.unwrap_or(s_min);
    let turn_max = (v8::or(opts.turn_max.unwrap_or(f64::NAN), 0.0) * PI) / 180.0;
    let tilt_max = (v8::or(opts.tilt_max.unwrap_or(f64::NAN), 0.0) * PI) / 180.0;
    let ramp = v8::max(-1.0, v8::min(1.0, v8::or(opts.ramp.unwrap_or(f64::NAN), 0.0)));
    if !(s_min > 0.0) || !(s_max > 0.0) {
        return Err(ScatterError::new("bad-size"));
    }
    let seed = opts.seed.unwrap_or(1.0);
    let mut rnd = crate::textures::rng(mix_seed(seed, 0x5bd1_e995));
    let n = points.len() as f64;
    let mut cen = [0.0, 0.0, 0.0];
    for q in points {
        for i in 0..3 {
            cen[i] += q.p[i] / n;
        }
    }
    let dist: Vec<f64> = points.iter().map(|q| len3(sub3(q.p, cen))).collect();
    let mut dmax = 1e-12f64;
    for &d in &dist {
        dmax = v8::max(dmax, d);
    }
    let pat = match opts.pattern {
        Some(p) if p.strength > 0.0 => Some(p),
        _ => None,
    };
    if let Some(p) = pat {
        if !(p.size > 0.0) {
            return Err(ScatterError::new("bad-patch"));
        }
    }
    let ps = pat.map(|p| v8::min(1.0, p.strength)).unwrap_or(0.0);
    let salts = [0x68e3_1da4u32, 0xb529_7a4d, 0x1b56_c4e9];
    let mut out: Vec<[f64; 16]> = Vec::with_capacity(points.len());
    for (idx, q) in points.iter().enumerate() {
        let mut r = [rnd(), rnd(), rnd(), rnd()];
        if let Some(p) = pat {
            for i in 0..3 {
                r[i] = (1.0 - ps) * r[i] + ps * pattern_at(q.p, p.size, f64::from(mix_seed(seed, salts[i])))?;
            }
        }
        let z = if opts.upright { [0.0, 0.0, 1.0] } else { unit3(q.n) };
        let (x, y) = frame_of(z);
        let d = dist.get(idx).copied().unwrap_or(0.0) / dmax;
        let mix_arg = (1.0 - ramp.abs()) * r[0] + if ramp >= 0.0 { ramp * d } else { -ramp * (1.0 - d) };
        let mix = clamp01(mix_arg);
        let f = s_min + mix * (s_max - s_min);
        let turn = (r[1] * 2.0 - 1.0) * turn_max;
        let tilt = r[2] * tilt_max;
        let tdir = r[3] * 2.0 * PI;
        // axes in the face's frame: turn about Z, then lean about a level axis at a random heading
        let rz = rot_about([0.0, 0.0, 1.0], turn);
        let rt = rot_about([tdir.jcos(), tdir.jsin(), 0.0], tilt);
        let loc = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| mv(&rt, mv(&rz, e)));
        let ax = loc.map(|e| {
            [x[0] * e[0] + y[0] * e[1] + z[0] * e[2], x[1] * e[0] + y[1] * e[1] + z[1] * e[2], x[2] * e[0] + y[2] * e[1] + z[2] * e[2]]
        });
        out.push([
            ax[0][0] * f,
            ax[0][1] * f,
            ax[0][2] * f,
            0.0,
            ax[1][0] * f,
            ax[1][1] * f,
            ax[1][2] * f,
            0.0,
            ax[2][0] * f,
            ax[2][1] * f,
            ax[2][2] * f,
            0.0,
            q.p[0],
            q.p[1],
            q.p[2],
            1.0,
        ]);
    }
    Ok(out)
}

/// `pickWeighted(n, weights, seed)`: which thing each of `n` copies is, by weights (more weight, more copies); the
/// same seed gives the same list. `seed` is the JS default 1 when omitted there.
pub fn pick_weighted(n: f64, weights: &[f64], seed: f64) -> Result<Vec<usize>, ScatterError> {
    if weights.is_empty() || weights.iter().any(|w| !(*w >= 0.0)) {
        return Err(ScatterError::new("bad-weights"));
    }
    let s: f64 = weights.iter().copied().sum();
    if !(s > 0.0) {
        return Err(ScatterError::new("bad-weights"));
    }
    check_count(n)?;
    let mut rnd = crate::textures::rng(mix_seed(seed, 0x27d4_eb2f));
    let mut cum = Vec::with_capacity(weights.len());
    let mut cs = 0.0;
    for &w in weights {
        cs += w;
        cum.push(cs);
    }
    let count = if n.is_finite() && n > 0.0 { n.trunc() as usize } else { 0 };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let x = rnd() * s;
        let mut i = 0usize;
        while i < cum.len() - 1 && cum[i] <= x {
            i += 1;
        }
        out.push(i);
    }
    Ok(out)
}
