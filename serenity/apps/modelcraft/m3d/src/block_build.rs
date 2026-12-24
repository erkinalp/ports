//! block-build.js (0.13 MW.112) — Build from blocks and brick building. No DOM, no manifold: model units in, the same
//! out.
//!
//! - [`fill_grid`] = `fillGrid`: ray-winding fill on a cell grid (`MAX_CELLS` 200): one ray along Z through every
//!   column of cell middles, nudged in X and Y and with edges settled by one fixed rule.
//! - [`blocks_tris`] = `blocksTris`: the outer faces of the filled cells, flat sides merged into rectangles, with the
//!   edge- and corner-touching split into 6-connected pieces.
//! - [`lay_bricks`] = `layBricks`: courses and running bond, cuts to the available brick lengths, the stacked-joint
//!   count and the brick counts; [`open_tops`] = `openTops`, [`counts_text`]/[`counts_csv`].
//! - [`brick_tris`] = `brickTris`: a brick as closed triangles (box and studs as one mesh); [`stud_prisms`] and
//!   [`course_tris`] = `studPrisms`/`courseTris`: the merged-course form with the studs as separate closed prisms.
//!
//! Ported from `modelcraft-v0.16.0/app/block-build.js`. The brick widths and lengths are cell counts (the JS uses them
//! as lattice indices in `layBricks`), so the port types them as whole numbers.
//!
//! Spec gaps: with a custom `lengths` list that holds no length small enough for a run (a run shorter than every
//! length), the JS `lengths.findIndex(...)` is −1 and the plan reads `lengths[-1]` (`undefined`) to make an invalid
//! brick; the port returns no plan for that run and leaves its cells to a shorter sheet, as the other offsets do.
//! `annulus` with an empty ring: the JS indexes `ring[NaN]` and pushes triangles with `undefined` corners; the port
//! returns no triangles.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::f64::consts::PI;

pub const MAX_CELLS: usize = 200;

/// A point in model units.
pub type P3 = [f64; 3];
/// A triangle `[[x,y,z],[x,y,z],[x,y,z]]`.
pub type Tri = [P3; 3];

/// A stud: diameter and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stud {
    pub d: f64,
    pub h: f64,
}

/// `BRICK_DEFAULTS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickDefaults {
    pub pitch: f64,
    pub course: f64,
    pub stud: Stud,
}

pub const BRICK_DEFAULTS: BrickDefaults = BrickDefaults { pitch: 8.0, course: 9.6, stud: Stud { d: 4.8, h: 1.7 } };

/// The filled cell grid `fillGrid` returns: `nx * ny * nz` cells, `bits[i + nx * (j + ny * k)]` 1 when filled.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub origin: P3,
    pub cell: P3,
    pub bits: Vec<u8>,
    pub filled: usize,
}

/// `fillGrid`'s result: `{ok:false, code:'empty'}`, `{ok:false, code:'too-many', factor, cell, cells}` or the grid.
#[derive(Clone, Debug, PartialEq)]
pub enum FillResult {
    Empty,
    TooMany { factor: f64, cell: P3, cells: [f64; 3] },
    Grid(Grid),
}

/// `fillGrid`'s options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FillOpts {
    pub cell: Option<P3>,
    pub origin: Option<P3>,
}

fn idx(g: &Grid, i: usize, j: usize, k: usize) -> usize {
    i + g.nx * (j + g.ny * k)
}

fn is_f(g: &Grid, bits: &[u8], i: i64, j: i64, k: i64) -> bool {
    i >= 0
        && j >= 0
        && k >= 0
        && i < g.nx as i64
        && j < g.ny as i64
        && k < g.nz as i64
        && bits[idx(g, i as usize, j as usize, k as usize)] == 1
}

/// The sign of `(b - a) × (p - a)`, evaluated from the end point that sorts first; the sign flips when reversed.
fn edge_side(a: [f64; 2], b: [f64; 2], px: f64, py: f64) -> (f64, f64) {
    let (mut a, mut b) = (a, b);
    let mut flip = 1.0;
    if b[0] < a[0] || (b[0] == a[0] && b[1] < a[1]) {
        core::mem::swap(&mut a, &mut b);
        flip = -1.0;
    }
    let v = (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
    (v * flip, flip)
}

/// `fillGrid(tris, {cell, origin})`: fill the cell grid from a triangle soup. A cell is filled when its middle lies
/// between a crossing going in and the next going out; crossings are summed with their direction (winding) so
/// overlapping solids fill as their union.
pub fn fill_grid(tris: &[Tri], opts: &FillOpts) -> FillResult {
    let cell = opts.cell.unwrap_or([1.0, 1.0, 1.0]);
    if tris.is_empty() || !cell.iter().all(|c| *c > 0.0) {
        return FillResult::Empty;
    }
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
    let origin = opts.origin.unwrap_or(lo);
    let mut n = [0.0f64; 3];
    for a in 0..3 {
        n[a] = 1.0f64.max(((hi[a] - origin[a]) / cell[a] - 1e-9).ceil());
    }
    let worst = n[0].max(n[1]).max(n[2]);
    if worst > MAX_CELLS as f64 {
        let mut m = f64::NEG_INFINITY;
        for a in 0..3 {
            let v = (hi[a] - origin[a]) / cell[a] / MAX_CELLS as f64;
            if v > m {
                m = v;
            }
        }
        let f = m * (1.0 + 1e-9);
        return FillResult::TooMany { factor: f, cell: [cell[0] * f, cell[1] * f, cell[2] * f], cells: n };
    }
    let (nx, ny, nz) = (n[0] as usize, n[1] as usize, n[2] as usize);
    let [cx, cy, cz] = cell;
    let mut bits = vec![0u8; nx * ny * nz];
    let mut cols: Vec<Vec<f64>> = vec![Vec::new(); nx * ny];
    let ex = cx * 1e-7 * 0.7071067811865476;
    let ey = cy * 1e-7 * 0.5773502691896258;
    for t in tris {
        let [a, b, c] = *t;
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area == 0.0 {
            continue;
        }
        let up = if area > 0.0 { 1.0 } else { -1.0 };
        let minx = a[0].min(b[0]).min(c[0]);
        let maxx = a[0].max(b[0]).max(c[0]);
        let miny = a[1].min(b[1]).min(c[1]);
        let maxy = a[1].max(b[1]).max(c[1]);
        let i0 = (((minx - origin[0]) / cx - 0.5).floor() - 1.0).max(0.0) as i64;
        let i1 = (((maxx - origin[0]) / cx - 0.5).ceil() + 1.0).min((nx - 1) as f64) as i64;
        let j0 = (((miny - origin[1]) / cy - 0.5).floor() - 1.0).max(0.0) as i64;
        let j1 = (((maxy - origin[1]) / cy - 0.5).ceil() + 1.0).min((ny - 1) as f64) as i64;
        // plane z = A.z + gx * (x - Ax) + gy * (y - Ay)
        let gx = ((b[2] - a[2]) * (c[1] - a[1]) - (c[2] - a[2]) * (b[1] - a[1])) / area;
        let gy = ((c[2] - a[2]) * (b[0] - a[0]) - (b[2] - a[2]) * (c[0] - a[0])) / area;
        for j in j0..=j1 {
            let py = origin[1] + (j as f64 + 0.5) * cy + ey;
            for i in i0..=i1 {
                let px = origin[0] + (i as f64 + 0.5) * cx + ex;
                let mut inside = true;
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    let (v, flip) = edge_side([p[0], p[1]], [q[0], q[1]], px, py);
                    let s = v * up;
                    if !(s > 0.0 || (s == 0.0 && flip * up > 0.0)) {
                        inside = false;
                        break;
                    }
                }
                if !inside {
                    continue;
                }
                let z = a[2] + gx * (px - a[0]) + gy * (py - a[1]);
                let ci = i as usize + nx * j as usize;
                cols[ci].push(z);
                cols[ci].push(up);
            }
        }
    }
    let mut filled = 0usize;
    for j in 0..ny {
        for i in 0..nx {
            let c = &cols[i + nx * j];
            if c.is_empty() {
                continue;
            }
            let m = c.len() / 2;
            let mut order: Vec<usize> = (0..m).collect();
            order.sort_by(|&p, &q| c[2 * p].partial_cmp(&c[2 * q]).unwrap_or(Ordering::Equal));
            let mut w = 0.0f64;
            for q in 0..m {
                let z = c[2 * order[q]];
                w += c[2 * order[q] + 1];
                // the cells whose middle lies from this crossing up to the next one are inside while the winding is
                // not zero
                let z_next = if q + 1 < m { c[2 * order[q + 1]] } else { f64::INFINITY };
                if w == 0.0 {
                    continue;
                }
                let mut k = ((z - origin[2]) / cz - 0.5).ceil().max(0.0);
                while k < nz as f64 {
                    let zm = origin[2] + (k + 0.5) * cz;
                    if zm < z {
                        k += 1.0;
                        continue;
                    }
                    if zm >= z_next {
                        break;
                    }
                    let bi = i + nx * (j + ny * k as usize);
                    if bits[bi] == 0 {
                        bits[bi] = 1;
                        filled += 1;
                    }
                    k += 1.0;
                }
            }
        }
    }
    FillResult::Grid(Grid { nx, ny, nz, origin, cell, bits, filled })
}

/// Split the filled cells into 6-connected pieces → one bits array per piece; and count the places where cells touch
/// only along an edge or at a corner (`countTouching`).
pub fn piece_bits(g: &Grid, bits: Option<&[u8]>) -> Vec<Vec<u8>> {
    let bits = bits.unwrap_or(&g.bits);
    let n = bits.len();
    let mut id = vec![0usize; n];
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for s in 0..n {
        if bits[s] == 0 || id[s] != 0 {
            continue;
        }
        let mut b = vec![0u8; n];
        let lab = out.len() + 1;
        id[s] = lab;
        stack.push(s);
        while let Some(c) = stack.pop() {
            b[c] = 1;
            let i = (c % g.nx) as i64;
            let j = ((c / g.nx) % g.ny) as i64;
            let k = (c / (g.nx * g.ny)) as i64;
            for (di, dj, dk) in [(1i64, 0i64, 0i64), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let a = i + di;
                let bb = j + dj;
                let cc = k + dk;
                if !is_f(g, bits, a, bb, cc) {
                    continue;
                }
                let q = a as usize + g.nx * (bb as usize + g.ny * cc as usize);
                if id[q] == 0 {
                    id[q] = lab;
                    stack.push(q);
                }
            }
        }
        out.push(b);
    }
    out
}

/// `countTouching(g, bits)`: the places where the filled cells touch only along an edge or at a corner.
pub fn count_touching(g: &Grid, bits: Option<&[u8]>) -> usize {
    let bits = bits.unwrap_or(&g.bits);
    let mut n = 0usize;
    let f = |i: i64, j: i64, k: i64| is_f(g, bits, i, j, k);
    for k in -1..g.nz as i64 {
        for j in -1..g.ny as i64 {
            for i in -1..g.nx as i64 {
                let c: Vec<bool> = [[0i64, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]]
                    .iter()
                    .map(|o| f(i + o[0], j + o[1], k + o[2]))
                    .collect();
                let cnt = c.iter().filter(|x| **x).count();
                if cnt == 0 || cnt == 8 {
                    continue;
                }
                let mut bad = false;
                // edge rings: cell pairs (a, b, c, d) around a lattice edge are the four cells of the 2×2 in a plane;
                // here the cube holds two rings per axis
                for ring in [[0usize, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
                    let r0 = c[ring[0]];
                    let r1 = c[ring[1]];
                    let r2 = c[ring[2]];
                    let r3 = c[ring[3]];
                    if r0 == r2 && r1 == r3 && r0 != r1 {
                        bad = true;
                    }
                }
                if !bad {
                    let comps = |want: bool| -> usize {
                        let left: Vec<usize> = (0..8).filter(|&q| c[q] == want).collect();
                        if left.is_empty() {
                            return 0;
                        }
                        let mut n = 0usize;
                        let mut seen = [false; 8];
                        for &s in &left {
                            if seen[s] {
                                continue;
                            }
                            n += 1;
                            let mut st = vec![s];
                            seen[s] = true;
                            while let Some(q) = st.pop() {
                                for bit in [1usize, 2, 4] {
                                    let o = q ^ bit;
                                    if c[o] == want && !seen[o] {
                                        seen[o] = true;
                                        st.push(o);
                                    }
                                }
                            }
                        }
                        n
                    };
                    if comps(true) > 1 || comps(false) > 1 {
                        bad = true;
                    }
                }
                if bad {
                    n += 1;
                }
            }
        }
    }
    n
}

/// One outer-face rectangle: axis `d`, side `s` (+1 high, −1 low), plane `p`, and the span `u0..u1`, `v0..v1` in
/// the two other axes (`u = (d+1)%3`, `v = (d+2)%3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub d: usize,
    pub s: i32,
    pub p: usize,
    pub u0: usize,
    pub u1: usize,
    pub v0: usize,
    pub v1: usize,
}

/// The outer faces of the filled cells as maximal rectangles (module-private in the JS).
pub fn rects_of(g: &Grid, bits: &[u8]) -> Vec<Rect> {
    let dims = [g.nx, g.ny, g.nz];
    let mut rects: Vec<Rect> = Vec::new();
    for d in 0..3 {
        let u = (d + 1) % 3;
        let v = (d + 2) % 3;
        let nu = dims[u];
        let nv = dims[v];
        for s in [1i32, -1] {
            for p in 0..=dims[d] {
                let mut mask = vec![0u8; nu * nv];
                let at = |a: usize, b: usize, q: i64| -> bool {
                    let mut c = [0i64; 3];
                    c[d] = q;
                    c[u] = a as i64;
                    c[v] = b as i64;
                    is_f(g, bits, c[0], c[1], c[2])
                };
                for b in 0..nv {
                    for a in 0..nu {
                        let low_f = at(a, b, p as i64 - 1);
                        let high_f = at(a, b, p as i64);
                        if if s == 1 { low_f && !high_f } else { !low_f && high_f } {
                            mask[a + nu * b] = 1;
                        }
                    }
                }
                for b in 0..nv {
                    for a in 0..nu {
                        if mask[a + nu * b] == 0 {
                            continue;
                        }
                        let mut a1 = a + 1;
                        while a1 < nu && mask[a1 + nu * b] != 0 {
                            a1 += 1;
                        }
                        let mut b1 = b + 1;
                        while b1 < nv {
                            let mut all = true;
                            for q in a..a1 {
                                if mask[q + nu * b1] == 0 {
                                    all = false;
                                    break;
                                }
                            }
                            if !all {
                                break;
                            }
                            b1 += 1;
                        }
                        for bb in b..b1 {
                            for q in a..a1 {
                                mask[q + nu * bb] = 0;
                            }
                        }
                        rects.push(Rect { d, s, p, u0: a, u1: a1, v0: b, v1: b1 });
                    }
                }
            }
        }
    }
    rects
}

/// The rectangles as model-unit triangles, walls counter-clockwise seen from +d, split at corners other rectangles
/// share (module-private in the JS).
pub fn tris_from_rects(g: &Grid, rects: &[Rect]) -> Vec<Tri> {
    let dims = [g.nx, g.ny, g.nz];
    let pt = |r: &Rect, a: f64, b: f64| -> P3 {
        let mut c = [0.0f64; 3];
        c[r.d] = r.p as f64;
        c[(r.d + 1) % 3] = a;
        c[(r.d + 2) % 3] = b;
        c
    };
    let key = |c: &P3| -> u64 { (c[0] as u64) + (dims[0] as u64 + 1) * ((c[1] as u64) + (dims[1] as u64 + 1) * (c[2] as u64)) };
    let mut corners: HashSet<u64> = HashSet::new();
    for r in rects {
        for (a, b) in [(r.u0, r.v0), (r.u1, r.v0), (r.u1, r.v1), (r.u0, r.v1)] {
            corners.insert(key(&pt(r, a as f64, b as f64)));
        }
    }
    let world = |c: P3| -> P3 { [g.origin[0] + c[0] * g.cell[0], g.origin[1] + c[1] * g.cell[1], g.origin[2] + c[2] * g.cell[2]] };
    let mut tris: Vec<Tri> = Vec::new();
    for r in rects {
        // the border walked counter-clockwise (seen from +d), with every lattice point of the border that another
        // rectangle has as a corner
        let mut ring: Vec<(usize, usize)> = Vec::new();
        for a in r.u0..r.u1 {
            ring.push((a, r.v0));
        }
        for b in r.v0..r.v1 {
            ring.push((r.u1, b));
        }
        for a in (r.u0 + 1..=r.u1).rev() {
            ring.push((a, r.v1));
        }
        for b in (r.v0 + 1..=r.v1).rev() {
            ring.push((r.u0, b));
        }
        let is_corner = |a: usize, b: usize| -> bool { (a == r.u0 || a == r.u1) && (b == r.v0 || b == r.v1) };
        let poly: Vec<(usize, usize)> =
            ring.into_iter().filter(|&(a, b)| is_corner(a, b) || corners.contains(&key(&pt(r, a as f64, b as f64)))).collect();
        let mut p: Vec<P3> = poly.iter().map(|&(a, b)| world(pt(r, a as f64, b as f64))).collect();
        if r.s < 0 {
            p.reverse();
        }
        if p.len() == 4 {
            tris.push([p[0], p[1], p[2]]);
            tris.push([p[0], p[2], p[3]]);
            continue;
        }
        let mid = world(pt(r, (r.u0 + r.u1) as f64 / 2.0, (r.v0 + r.v1) as f64 / 2.0));
        for q in 0..p.len() {
            tris.push([mid, p[q], p[(q + 1) % p.len()]]);
        }
    }
    tris
}

/// `blocksTris`' result.
#[derive(Clone, Debug, PartialEq)]
pub struct BlocksTris {
    pub tris: Vec<Tri>,
    pub pieces: Vec<Vec<Tri>>,
    pub touching: usize,
    pub rects: usize,
}

/// `blocksTris(grid, {bits})`: outer faces only, flat sides merged; pieces split where cells touch only at an edge or
/// a corner.
pub fn blocks_tris(grid: &Grid, bits: Option<&[u8]>) -> BlocksTris {
    let bits = bits.unwrap_or(&grid.bits);
    let touching = count_touching(grid, Some(bits));
    let sets: Vec<Vec<u8>> = if touching != 0 { piece_bits(grid, Some(bits)) } else { vec![bits.to_vec()] };
    let mut pieces: Vec<Vec<Tri>> = Vec::new();
    let mut all_rects = 0usize;
    for b in &sets {
        let rects = rects_of(grid, b);
        all_rects += rects.len();
        pieces.push(tris_from_rects(grid, &rects));
    }
    let tris: Vec<Tri> = pieces.iter().flat_map(|p| p.iter().copied()).collect();
    BlocksTris { tris, pieces, touching, rects: all_rects }
}

/// A brick: cell origin `(i, j, k)`, `w` cells across and `l` along `dir` (`"x"` or `"y"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brick {
    pub i: usize,
    pub j: usize,
    pub k: usize,
    pub w: usize,
    pub l: usize,
    pub dir: &'static str,
}

/// A brick count row: `{w, l, n}` with `w <= l`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrickCount {
    pub w: usize,
    pub l: usize,
    pub n: usize,
}

/// `layBricks`' stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayStats {
    pub stacked_joints: usize,
    pub bricks: usize,
    pub courses: usize,
}

/// `layBricks`' result.
#[derive(Clone, Debug, PartialEq)]
pub struct LayResult {
    pub bricks: Vec<Brick>,
    pub counts: Vec<BrickCount>,
    pub stats: LayStats,
}

/// `layBricks(grid, {widths, lengths})`: courses and running bond. `widths` defaults to `[2, 1]` and `lengths` to
/// `[8, 6, 4, 3, 2, 1]` (both sorted widest first). Each course lies along X on even layers (Y when the plan cannot
/// run along its own axis), tries the plan with 0, 1 and 2 shortened end pieces and keeps the one with the fewest
/// joints stacked over the course below.
pub fn lay_bricks(grid: &Grid, widths: Option<&[usize]>, lengths: Option<&[usize]>) -> LayResult {
    let mut widths: Vec<usize> = widths.map(|w| w.to_vec()).unwrap_or_else(|| vec![2, 1]);
    widths.sort_by(|a, b| b.cmp(a));
    let mut lengths: Vec<usize> = lengths.map(|l| l.to_vec()).unwrap_or_else(|| vec![8, 6, 4, 3, 2, 1]);
    lengths.sort_by(|a, b| b.cmp(a));
    let (nx, ny, nz) = (grid.nx, grid.ny, grid.nz);
    let mut bricks: Vec<Brick> = Vec::new();
    let mut below: Option<Vec<isize>> = None;
    let mut ids_all: Vec<Vec<isize>> = Vec::new();
    for k in 0..nz {
        let mut ids = vec![-1isize; nx * ny];
        let filled = |i: i64, j: i64| -> bool {
            i >= 0 && j >= 0 && i < nx as i64 && j < ny as i64 && grid.bits[idx(grid, i as usize, j as usize, k)] == 1
        };
        // longest run along each axis decides a course that cannot run along its own axis (a wall one cell thick)
        let max_run = |along_x: bool| -> usize {
            let mut best = 0usize;
            let (a_len, t_len) = if along_x { (nx, ny) } else { (ny, nx) };
            for t in 0..t_len {
                let mut r = 0usize;
                for a in 0..a_len {
                    let f = if along_x { filled(a as i64, t as i64) } else { filled(t as i64, a as i64) };
                    if f {
                        r += 1;
                        if r > best {
                            best = r;
                        }
                    } else {
                        r = 0;
                    }
                }
            }
            best
        };
        let mut along_x = k % 2 == 0;
        if max_run(along_x) <= 1 && max_run(!along_x) > 1 {
            along_x = !along_x;
        }
        let (a_len, t_len) = if along_x { (nx, ny) } else { (ny, nx) };
        let fl = |a: i64, t: i64| -> bool { if along_x { filled(a, t) } else { filled(t, a) } };
        let mut used = vec![0u8; a_len * t_len];
        let free = |a: i64, t: i64, used: &[u8]| -> bool {
            t >= 0 && t < t_len as i64 && a >= 0 && a < a_len as i64 && fl(a, t) && used[a as usize + a_len * t as usize] == 0
        };
        // is the plane between cell a-1 and a, in row t, already a joint in the course below
        let stacked_at = |a: i64, t: i64| -> bool {
            let Some(below) = below.as_ref() else { return false };
            let (i0, j0, i1, j1) = if along_x { (a - 1, t, a, t) } else { (t, a - 1, t, a) };
            if i0 < 0 || j0 < 0 || i1 >= nx as i64 || j1 >= ny as i64 {
                return false;
            }
            let p = below[i0 as usize + nx * j0 as usize];
            let q = below[i1 as usize + nx * j1 as usize];
            p >= 0 && q >= 0 && p != q
        };
        let plan = |a0: usize, len: usize, t: usize, w: usize, shorter: usize| -> Option<(Vec<(usize, usize)>, usize)> {
            let mut out: Vec<(usize, usize)> = Vec::new();
            let mut pos = a0;
            let mut first = true;
            while pos < a0 + len {
                let room = a0 + len - pos;
                let mut at: i64 = match lengths.iter().position(|&x| x <= room) {
                    Some(at) => at as i64,
                    None => -1,
                };
                if first && shorter != 0 {
                    at += shorter as i64;
                    if at >= lengths.len() as i64 {
                        return None;
                    }
                }
                // Spec gap: the JS reads lengths[-1] (undefined) here when no length fits a run
                if at < 0 {
                    return None;
                }
                let l = lengths[at as usize];
                out.push((pos, l));
                pos += l;
                first = false;
            }
            let mut stacked = 0usize;
            for q in 1..out.len() {
                for r in 0..w {
                    if stacked_at(out[q].0 as i64, (t + r) as i64) {
                        stacked += 1;
                    }
                }
            }
            Some((out, stacked))
        };
        for t in 0..t_len {
            for &w in &widths {
                let mut a = 0usize;
                while a < a_len {
                    let ok = |x: usize, used: &[u8]| -> bool {
                        for r in 0..w {
                            if !free(x as i64, t as i64 + r as i64, used) {
                                return false;
                            }
                        }
                        true
                    };
                    if !ok(a, &used) {
                        a += 1;
                        continue;
                    }
                    let mut b = a;
                    while b < a_len && ok(b, &used) {
                        b += 1;
                    }
                    let mut best: Option<(Vec<(usize, usize)>, usize)> = None;
                    for s in 0..3usize {
                        let p = plan(a, b - a, t, w, s);
                        if let Some(p) = p {
                            let take = match &best {
                                None => true,
                                Some(bs) => p.1 < bs.1,
                            };
                            if take {
                                best = Some(p);
                            }
                        }
                        if let Some(bs) = &best {
                            if bs.1 == 0 {
                                break;
                            }
                        }
                    }
                    if let Some((out, _)) = best {
                        for &(pos, l) in &out {
                            let id = bricks.len() as isize;
                            for r in 0..w {
                                for q in 0..l {
                                    used[pos + q + a_len * (t + r)] = 1;
                                    let (i, j) = if along_x { (pos + q, t + r) } else { (t + r, pos + q) };
                                    ids[i + nx * j] = id;
                                }
                            }
                            bricks.push(if along_x {
                                Brick { i: pos, j: t, k, w, l, dir: "x" }
                            } else {
                                Brick { i: t, j: pos, k, w, l, dir: "y" }
                            });
                        }
                    }
                    a = b;
                }
            }
        }
        below = Some(ids.clone());
        ids_all.push(ids);
    }
    // joints of one course that sit right over joints of the course below, per cell edge
    let mut stacked_joints = 0usize;
    for k in 1..nz {
        let up = &ids_all[k];
        let dn = &ids_all[k - 1];
        for j in 0..ny {
            for i in 0..nx {
                for (di, dj) in [(1usize, 0usize), (0usize, 1usize)] {
                    let i2 = i + di;
                    let j2 = j + dj;
                    if i2 >= nx || j2 >= ny {
                        continue;
                    }
                    let a = up[i + nx * j];
                    let b = up[i2 + nx * j2];
                    let c = dn[i + nx * j];
                    let d = dn[i2 + nx * j2];
                    if a >= 0 && b >= 0 && a != b && c >= 0 && d >= 0 && c != d {
                        stacked_joints += 1;
                    }
                }
            }
        }
    }
    let mut counts: Vec<BrickCount> = Vec::new();
    for b in &bricks {
        let w = b.w.min(b.l);
        let l = b.w.max(b.l);
        if let Some(e) = counts.iter_mut().find(|e| e.w == w && e.l == l) {
            e.n += 1;
        } else {
            counts.push(BrickCount { w, l, n: 1 });
        }
    }
    counts.sort_by(|p, q| (q.w * q.l).cmp(&(p.w * p.l)).then(q.l.cmp(&p.l)));
    let n_bricks = bricks.len();
    LayResult { bricks, counts, stats: LayStats { stacked_joints, bricks: n_bricks, courses: nz } }
}

/// The studs that stand on a brick: for each of its cells, is nothing filled above it.
pub fn open_tops(grid: &Grid, brick: &Brick) -> Vec<bool> {
    let mut out = Vec::new();
    for r in 0..brick.w {
        for q in 0..brick.l {
            let i = if brick.dir == "x" { brick.i + q } else { brick.i + r };
            let j = if brick.dir == "x" { brick.j + r } else { brick.j + q };
            out.push(!is_f(grid, &grid.bits, i as i64, j as i64, brick.k as i64 + 1));
        }
    }
    out
}

/// `openTop` for [`brick_tris`]: the null case (every cell has a stud), the `openTops` array, or the JS callback
/// `open(a, b)` (cell offsets: `a` along the brick's length for `"x"`, across for `"y"`).
pub enum OpenTop<'a> {
    Cells(&'a [bool]),
    Fn(&'a dyn Fn(usize, usize) -> bool),
}

/// `brickTris`' options.
#[derive(Default)]
pub struct BrickOpts<'a> {
    pub pitch: Option<f64>,
    pub course: Option<f64>,
    pub stud: Option<Stud>,
    pub stud_sides: Option<usize>,
    pub origin: Option<P3>,
    pub open_top: Option<OpenTop<'a>>,
}

/// `studPrisms`' options: pitch, course and stud are required, the sides default to 12 and the origin to `[0, 0, 0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrismOpts {
    pub pitch: f64,
    pub course: f64,
    pub stud: Stud,
    pub stud_sides: Option<usize>,
    pub origin: Option<P3>,
}

fn ring_pts(cx: f64, cy: f64, rad: f64, n: usize, z: f64) -> Vec<P3> {
    (0..n)
        .map(|m| {
            let a = 2.0 * PI * m as f64 / n as f64;
            [cx + rad * a.cos(), cy + rad * a.sin(), z]
        })
        .collect()
}

/// A cell's top square with the stud's ring cut in: 16 triangles between the square and a 12-sided ring, no boolean.
/// (Module-private in the JS; `ring` is the stud ring at height `z`.)
pub fn annulus(x0: f64, y0: f64, x1: f64, y1: f64, ring: &[P3], z: f64) -> Vec<Tri> {
    let n = ring.len();
    if n == 0 {
        return Vec::new();
    }
    let o_pts: [P3; 4] = [[x1, y0, z], [x1, y1, z], [x0, y1, z], [x0, y0, z]];
    let oa = [-45.0, 45.0, 135.0, 225.0, 315.0];
    let mut out: Vec<Tri> = Vec::new();
    // the ring is walked from its first vertex at or after -45° (a ring of n points at 360/n degrees, the first at 0°)
    let step = 360.0 / n as f64;
    let s0 = (-45.0 / step).ceil() as i64;
    let ia = |m: i64| (s0 + m) as f64 * step;
    let i_of = |m: i64| -> usize { (((s0 + m) % n as i64 + n as i64) % n as i64) as usize };
    let mut o = 0usize;
    let mut m = 0i64;
    let n_i = n as i64;
    while o < 4 || m < n_i {
        let next_o = if o < 4 { oa[o + 1] } else { f64::INFINITY };
        let next_i = if m < n_i { ia(m + 1) } else { f64::INFINITY };
        if o < 4 && (m >= n_i || next_o <= next_i) {
            out.push([o_pts[o % 4], o_pts[(o + 1) % 4], ring[i_of(m)]]);
            o += 1;
        } else {
            out.push([ring[i_of(m)], o_pts[o % 4], ring[i_of(m + 1)]]);
            m += 1;
        }
    }
    out
}

fn quad(tris: &mut Vec<Tri>, a: P3, b: P3, c: P3, d: P3) {
    tris.push([a, b, c]);
    tris.push([a, c, d]);
}

/// `brickTris(brick, {pitch, course, stud, studSides, openTop, origin})`: a brick as closed triangles (box + studs
/// as one mesh). Each cell top is its own square, with the stud ring cut in through [`annulus`]; with `openTop`
/// false or a zero stud that cell keeps a flat closed top.
pub fn brick_tris(brick: &Brick, opts: &BrickOpts) -> Vec<Tri> {
    let pitch = opts.pitch.unwrap_or(BRICK_DEFAULTS.pitch);
    let course = opts.course.unwrap_or(BRICK_DEFAULTS.course);
    let stud = opts.stud.unwrap_or(BRICK_DEFAULTS.stud);
    let sides = opts.stud_sides.filter(|&s| s != 0).unwrap_or(12);
    let org = opts.origin.unwrap_or([0.0, 0.0, 0.0]);
    let (lx, ly) = if brick.dir == "x" { (brick.l, brick.w) } else { (brick.w, brick.l) };
    let x = |a: f64| org[0] + (brick.i as f64 + a) * pitch;
    let y = |a: f64| org[1] + (brick.j as f64 + a) * pitch;
    let z0 = org[2] + brick.k as f64 * course;
    let z1 = z0 + course;
    let mut tris: Vec<Tri> = Vec::new();
    // bottom, normal down, and the top, one square per cell so every edge between cells is shared
    for b in 0..ly {
        for a in 0..lx {
            let x0 = x(a as f64);
            let x1 = x(a as f64 + 1.0);
            let y0 = y(b as f64);
            let y1 = y(b as f64 + 1.0);
            quad(&mut tris, [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]);
            let local = if brick.dir == "x" { b * brick.l + a } else { a * brick.l + b };
            let has = match &opts.open_top {
                None => true,
                Some(OpenTop::Cells(cells)) => cells.get(local).copied().unwrap_or(false),
                Some(OpenTop::Fn(f)) => f(a, b),
            };
            if !has || !(stud.d > 0.0) || !(stud.h > 0.0) {
                quad(&mut tris, [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]);
                continue;
            }
            let cx = (x0 + x1) / 2.0;
            let cy = (y0 + y1) / 2.0;
            let rad = stud.d / 2.0;
            let ring = ring_pts(cx, cy, rad, sides, z1);
            tris.extend(annulus(x0, y0, x1, y1, &ring, z1));
            let top: Vec<P3> = ring.iter().map(|p| [p[0], p[1], z1 + stud.h]).collect();
            for m in 0..sides {
                let n = (m + 1) % sides;
                quad(&mut tris, ring[m], ring[n], top[n], top[m]);
            }
            if sides >= 2 {
                for m in 1..sides - 1 {
                    tris.push([top[0], top[m], top[m + 1]]);
                }
            }
        }
    }
    // four walls, one quad per cell edge
    for a in 0..lx {
        quad(
            &mut tris,
            [x(a as f64), y(0.0), z0],
            [x(a as f64 + 1.0), y(0.0), z0],
            [x(a as f64 + 1.0), y(0.0), z1],
            [x(a as f64), y(0.0), z1],
        );
        quad(
            &mut tris,
            [x(a as f64 + 1.0), y(ly as f64), z0],
            [x(a as f64), y(ly as f64), z0],
            [x(a as f64), y(ly as f64), z1],
            [x(a as f64 + 1.0), y(ly as f64), z1],
        );
    }
    for b in 0..ly {
        quad(
            &mut tris,
            [x(lx as f64), y(b as f64), z0],
            [x(lx as f64), y(b as f64 + 1.0), z0],
            [x(lx as f64), y(b as f64 + 1.0), z1],
            [x(lx as f64), y(b as f64), z1],
        );
        quad(
            &mut tris,
            [x(0.0), y(b as f64 + 1.0), z0],
            [x(0.0), y(b as f64), z0],
            [x(0.0), y(b as f64), z1],
            [x(0.0), y(b as f64 + 1.0), z1],
        );
    }
    tris
}

/// Studs of a whole course as separate closed prisms standing a hundredth of a millimetre (0.6% of their height)
/// into the slab (used by the merged-course form).
pub fn stud_prisms(grid: &Grid, k: usize, opts: &PrismOpts) -> Vec<Tri> {
    let mut tris: Vec<Tri> = Vec::new();
    let origin = opts.origin.unwrap_or([0.0, 0.0, 0.0]);
    let sides = opts.stud_sides.unwrap_or(12);
    let z1 = origin[2] + (k as f64 + 1.0) * opts.course;
    let sink = opts.stud.h * 0.006;
    for j in 0..grid.ny {
        for i in 0..grid.nx {
            if !is_f(grid, &grid.bits, i as i64, j as i64, k as i64) || is_f(grid, &grid.bits, i as i64, j as i64, k as i64 + 1) {
                continue;
            }
            let ring0 = ring_pts(
                origin[0] + (i as f64 + 0.5) * opts.pitch,
                origin[1] + (j as f64 + 0.5) * opts.pitch,
                opts.stud.d / 2.0,
                sides,
                z1 - sink,
            );
            let ring1: Vec<P3> = ring0.iter().map(|p| [p[0], p[1], z1 + opts.stud.h]).collect();
            for m in 0..sides {
                let n = (m + 1) % sides;
                tris.push([ring0[m], ring0[n], ring1[n]]);
                tris.push([ring0[m], ring1[n], ring1[m]]);
            }
            for m in 1..sides.saturating_sub(1) {
                tris.push([ring1[0], ring1[m], ring1[m + 1]]);
                tris.push([ring0[0], ring0[m + 1], ring0[m]]);
            }
        }
    }
    tris
}

/// `courseTris`' result.
#[derive(Clone, Debug, PartialEq)]
pub struct CourseTris {
    pub tris: Vec<Tri>,
    pub pieces: Vec<Vec<Tri>>,
    pub touching: usize,
}

/// One course as merged outer faces plus its studs.
pub fn course_tris(grid: &Grid, k: usize, opts: &PrismOpts) -> CourseTris {
    let mut bits = vec![0u8; grid.bits.len()];
    if k < grid.nz {
        for j in 0..grid.ny {
            for i in 0..grid.nx {
                let at = idx(grid, i, j, k);
                if grid.bits[at] != 0 {
                    bits[at] = 1;
                }
            }
        }
    }
    let b = blocks_tris(grid, Some(&bits));
    let mut tris = b.tris.clone();
    tris.extend(stud_prisms(grid, k, opts));
    CourseTris { tris, pieces: b.pieces, touching: b.touching }
}

/// The brick counts as the page's list: one `«w» × «l»: «n»` line per row.
pub fn counts_text(counts: &[BrickCount]) -> String {
    counts.iter().map(|c| format!("{} × {}: {}", c.w, c.l, c.n)).collect::<Vec<_>>().join("\n")
}

/// The brick counts as CSV: a header row and one `w,l,n` row per count, each line ended by `\n`.
pub fn counts_csv(counts: &[BrickCount]) -> String {
    let mut lines: Vec<String> = vec!["width,length,count".to_string()];
    lines.extend(counts.iter().map(|c| format!("{},{},{}", c.w, c.l, c.n)));
    format!("{}\n", lines.join("\n"))
}
