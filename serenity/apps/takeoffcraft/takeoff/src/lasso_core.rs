//! `lasso-core.js` — lasso selection for any 2D app (0.4 part 2, T.4 / T.5). Import-free and DOM-free.
//!
//! Press and drag on an empty spot draws a freehand lasso. Its mode follows the first sideways move, as in AutoCAD: to
//! the right = window (wholly inside), to the left = crossing (inside or touching); Space while dragging cycles window →
//! crossing → fence (what the open path crosses). A click, then a second click, stays the app's rectangle.
//!
//!   lasso_mode(start, cur, minPx) → 'window' | 'crossing' | None   (screen points; None until it has moved sideways)
//!   next_mode(mode)               → the mode Space switches to
//!   thin(pts, minStep)            → the pointer's path without crowded points (ends kept)
//!   point_in_poly(p, pts)         → even-odd test; the lasso closes itself from its last point to its first
//!   segs_cross(ax, ay, bx, by, cx, cy, dx, dy) → do two segments touch
//!   lasso_select(items, pts, mode, { box, segs, filled }) → the indices of the items it selects, in order:
//!     box(item)    → Some(Box2) in the lasso's coordinates
//!     segs(item)   → [[x1, y1, x2, y2], …] the item's outline as segments (flatten curves; a point = one zero-length seg)
//!     filled(item) → optional: true for an area (a fill, a text box) — a lasso drawn inside it touches it (crossing)
//!
//! The lasso's own segments are bucketed in a coarse grid, so an item's segment is tested only against the lasso segments
//! near it (a freehand lasso has hundreds; ink on a big set has thousands of strokes), as in the JS.

use cc_m3d::js::{hypot2, max, min};

/// A JS number clamped to an index (the JS array index); used only for the bounded grid cell indexes here.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn f2u(x: f64) -> u64 {
    if x.is_finite() && x >= 0.0 { x.min(9.0e15) as u64 } else { 0 }
}

fn f2usize(x: f64) -> usize {
    usize::try_from(f2u(x)).unwrap_or(usize::MAX)
}

/// A screen point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
/// An item's screen box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

pub const LASSO_MODES: [&str; 3] = ["window", "crossing", "fence"];

/// `nextMode(mode)`: the mode Space switches to; a mode not in the list goes to 'window' (indexOf −1 + 1 = 0).
pub fn next_mode(m: &str) -> &'static str {
    let i = LASSO_MODES.iter().position(|x| *x == m).map_or(0, |i| (i + 1) % 3);
    LASSO_MODES.get(i).copied().unwrap_or("window")
}

fn dist(a: Pt, b: Pt) -> f64 {
    hypot2(a.x - b.x, a.y - b.y)
}

/// `lassoMode(start, cur, minPx)`: the lasso's mode once the pointer has moved sideways by at least minPx
/// (the JS default is 6).
pub fn lasso_mode(start: Pt, cur: Pt, min_px: f64) -> Option<&'static str> {
    let dx = cur.x - start.x;
    if dx.abs() < min_px {
        return None;
    }
    Some(if dx > 0.0 { "window" } else { "crossing" })
}

/// `thin(pts, minStep)`: the pointer's path without crowded points (the ends are kept).
pub fn thin(pts: &[Pt], min_step: f64) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::new();
    for &p in pts {
        if out.last().is_none_or(|l| dist(*l, p) >= min_step) {
            out.push(p);
        }
    }
    if let (true, Some(&l), Some(&last)) = (pts.len() > 1, out.last(), pts.last())
        && dist(l, last) > 1e-12
    {
        out.push(last);
    }
    out
}

/// `pointInPoly(p, pts)` (even-odd; the lasso closes itself from its last point to its first).
pub fn point_in_poly(p: Pt, pts: &[Pt]) -> bool {
    let mut inside = false;
    let n = pts.len();
    if n == 0 {
        return false;
    }
    let mut j = n.saturating_sub(1);
    for i in 0..n {
        if let (Some(a), Some(b)) = (pts.get(i), pts.get(j))
            && (a.y > p.y) != (b.y > p.y)
            && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn orient(px: f64, py: f64, qx: f64, qy: f64, rx: f64, ry: f64) -> i32 {
    let v = (qx - px) * (ry - py) - (qy - py) * (rx - px);
    if v.abs() < 1e-12 {
        0
    } else if v > 0.0 {
        1
    } else {
        -1
    }
}

fn on_seg(px: f64, py: f64, qx: f64, qy: f64, rx: f64, ry: f64) -> bool {
    min(px, qx) - 1e-12 <= rx && rx <= max(px, qx) + 1e-12 && min(py, qy) - 1e-12 <= ry && ry <= max(py, qy) + 1e-12
}

/// Do segments AB and CD touch (collinear overlaps included)?
pub fn segs_cross(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, dx: f64, dy: f64) -> bool {
    let o1 = orient(ax, ay, bx, by, cx, cy);
    let o2 = orient(ax, ay, bx, by, dx, dy);
    let o3 = orient(cx, cy, dx, dy, ax, ay);
    let o4 = orient(cx, cy, dx, dy, bx, by);
    if o1 != o2 && o3 != o4 {
        return true;
    }
    (o1 == 0 && on_seg(ax, ay, bx, by, cx, cy))
        || (o2 == 0 && on_seg(ax, ay, bx, by, dx, dy))
        || (o3 == 0 && on_seg(cx, cy, dx, dy, ax, ay))
        || (o4 == 0 && on_seg(cx, cy, dx, dy, bx, by))
}

/// Matches onSeg's slack, so a box test never rejects a pair segs_cross would call touching.
const PAD: f64 = 1e-12;

fn cell_index(g: usize, size: f64, origin: f64, x: f64) -> usize {
    let last = (g as f64) - 1.0;
    let c = max(0.0, min(last, ((x - origin) / size).floor()));
    f2usize(c)
}

/// The lasso's own segments, packed flat with a box each and bucketed in a coarse grid.
struct LassoIndex {
    seg: Vec<[f64; 4]>,
    g: usize,
    cw: f64,
    ch: f64,
    lx0: f64,
    ly0: f64,
    lx1: f64,
    ly1: f64,
    cells: Vec<Vec<usize>>,
    seen: Vec<u32>,
    stamp: u32,
}

impl LassoIndex {
    /// Does segment (ax, ay)-(bx, by) touch any lasso segment?
    fn hit(&mut self, ax: f64, ay: f64, bx: f64, by: f64) -> bool {
        let x0 = min(ax, bx) - PAD;
        let x1 = max(ax, bx) + PAD;
        let y0 = min(ay, by) - PAD;
        let y1 = max(ay, by) + PAD;
        if x1 < self.lx0 || x0 > self.lx1 || y1 < self.ly0 || y0 > self.ly1 {
            return false;
        }
        self.stamp = self.stamp.wrapping_add(1);
        let stamp = self.stamp;
        let (g, cw, ch, lx0, ly0) = (self.g, self.cw, self.ch, self.lx0, self.ly0);
        let i0 = cell_index(g, cw, lx0, x0);
        let i1 = cell_index(g, cw, lx0, x1);
        let j0 = cell_index(g, ch, ly0, y0);
        let j1 = cell_index(g, ch, ly0, y1);
        let cells = &self.cells;
        let seg = &self.seg;
        let seen = &mut self.seen;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let Some(cell) = cells.get(j.saturating_mul(g).saturating_add(i)) else { continue };
                for &s in cell {
                    let Some(mark) = seen.get_mut(s) else { continue };
                    if *mark == stamp {
                        continue;
                    }
                    *mark = stamp;
                    let Some(&[cx, cy, dx, dy]) = seg.get(s) else { continue };
                    if max(cx, dx) < x0 || min(cx, dx) > x1 || max(cy, dy) < y0 || min(cy, dy) > y1 {
                        continue;
                    }
                    if segs_cross(ax, ay, bx, by, cx, cy, dx, dy) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn lasso_index(pts: &[Pt], mode: &str, lx0: f64, ly0: f64, lx1: f64, ly1: f64) -> LassoIndex {
    let n0 = if mode == "fence" { pts.len().saturating_sub(1) } else { pts.len() };
    let mut seg: Vec<[f64; 4]> = Vec::new();
    if !pts.is_empty() {
        for i in 0..n0 {
            let (Some(&a), Some(&b)) = (pts.get(i), pts.get(i.saturating_add(1) % pts.len())) else { continue };
            if dist(a, b) > 1e-12 {
                seg.push([a.x, a.y, b.x, b.y]);
            }
        }
    }
    let n = seg.len();
    let g_f = max(1.0, min(64.0, (n as f64).sqrt().ceil()));
    let g = f2usize(g_f);
    let cw = {
        let v = (lx1 - lx0) / g_f;
        if v == 0.0 || v.is_nan() { 1.0 } else { v }
    };
    let ch = {
        let v = (ly1 - ly0) / g_f;
        if v == 0.0 || v.is_nan() { 1.0 } else { v }
    };
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); g.saturating_mul(g)];
    for (s, sg) in seg.iter().enumerate() {
        let [ax, ay, bx, by] = *sg;
        let i0 = cell_index(g, cw, lx0, min(ax, bx) - PAD);
        let i1 = cell_index(g, cw, lx0, max(ax, bx) + PAD);
        let j0 = cell_index(g, ch, ly0, min(ay, by) - PAD);
        let j1 = cell_index(g, ch, ly0, max(ay, by) + PAD);
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(c) = cells.get_mut(j.saturating_mul(g).saturating_add(i)) {
                    c.push(s);
                }
            }
        }
    }
    LassoIndex { seg, g, cw, ch, lx0, ly0, lx1, ly1, cells, seen: vec![0; n], stamp: 0 }
}

/// With no segment touching the lasso, each segment lies wholly on one side of it, so a segment that starts where the
/// last one ended shares its side: only the start of each run needs the polygon test. every = true: does every run start
/// inside (window); every = false: does any run start inside (crossing).
fn runs_inside(ss: &[[f64; 4]], pts: &[Pt], every: bool) -> bool {
    let mut px = f64::NAN;
    let mut py = f64::NAN;
    let mut side = false;
    for s in ss {
        let [sx, sy, ex, ey] = *s;
        if sx != px || sy != py {
            side = point_in_poly(Pt { x: sx, y: sy }, pts);
        }
        if if every { !side } else { side } {
            return !every;
        }
        px = ex;
        py = ey;
    }
    every
}

/// `lassoSelect(items, pts, mode, { box, segs, filled })` → indices of the items it selects, in order.
pub fn lasso_select<T>(
    items: &[T],
    pts: &[Pt],
    mode: &str,
    bx: &dyn Fn(&T) -> Option<Box2>,
    segs: &dyn Fn(&T) -> Vec<[f64; 4]>,
    filled: &dyn Fn(&T) -> bool,
) -> Vec<usize> {
    let mut out = Vec::new();
    if pts.len() < 2 {
        return out;
    }
    let (mut lx0, mut ly0, mut lx1, mut ly1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pts {
        if p.x < lx0 {
            lx0 = p.x;
        }
        if p.y < ly0 {
            ly0 = p.y;
        }
        if p.x > lx1 {
            lx1 = p.x;
        }
        if p.y > ly1 {
            ly1 = p.y;
        }
    }
    let mut idx = lasso_index(pts, mode, lx0, ly0, lx1, ly1);
    if idx.seg.is_empty() || (mode != "fence" && pts.len() < 3) {
        return out;
    }
    for (k, it) in items.iter().enumerate() {
        let Some(b) = bx(it) else { continue };
        if !(b.max_x >= lx0 && b.min_x <= lx1 && b.max_y >= ly0 && b.min_y <= ly1) {
            continue;
        }
        let ss = segs(it);
        if mode == "fence" {
            if ss.iter().any(|s| idx.hit(s[0], s[1], s[2], s[3])) {
                out.push(k);
            }
            continue;
        }
        if mode == "window" {
            if !(b.min_x >= lx0 && b.max_x <= lx1 && b.min_y >= ly0 && b.max_y <= ly1) {
                continue;
            }
            let Some(first) = ss.first() else { continue };
            if !point_in_poly(Pt { x: first[0], y: first[1] }, pts) {
                continue;
            }
            if !ss.iter().any(|s| idx.hit(s[0], s[1], s[2], s[3])) && runs_inside(&ss, pts, true) {
                out.push(k);
            }
            continue;
        }
        if ss.iter().any(|s| idx.hit(s[0], s[1], s[2], s[3]))
            || runs_inside(&ss, pts, false)
            || (filled(it) && pts.iter().any(|q| q.x >= b.min_x && q.x <= b.max_x && q.y >= b.min_y && q.y <= b.max_y))
        {
            out.push(k);
        }
    }
    out
}
