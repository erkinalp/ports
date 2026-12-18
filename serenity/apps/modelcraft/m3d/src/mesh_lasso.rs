//! mesh/lasso-select.js (0.14) — Lasso select in a mesh being edited: the loop geometry and its even-odd point test.
//! This first part ports thin, makeLoop and inLoop from `modelcraft-v0.14.0/app/mesh/lasso-select.js`; lassoPick (which
//! needs the mesh, picker and camera) is open.

/// `thin(pts, step)`: the loop with points closer than `step` px to the last kept one dropped.
pub fn thin(pts: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let s2 = step * step;
    let mut out: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        let ok = match out.last() {
            None => true,
            Some(q) => (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) >= s2,
        };
        if ok {
            out.push([p[0], p[1]]);
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loop2 {
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// `makeLoop(pts)`: None when fewer than 3 points.
pub fn make_loop(pts: &[[f64; 2]]) -> Option<Loop2> {
    if pts.len() < 3 {
        return None;
    }
    let mut xs = Vec::with_capacity(pts.len());
    let mut ys = Vec::with_capacity(pts.len());
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pts {
        xs.push(p[0]);
        ys.push(p[1]);
        if p[0] < x0 {
            x0 = p[0];
        }
        if p[0] > x1 {
            x1 = p[0];
        }
        if p[1] < y0 {
            y0 = p[1];
        }
        if p[1] > y1 {
            y1 = p[1];
        }
    }
    Some(Loop2 { xs, ys, x0, y0, x1, y1 })
}

/// `inLoop(loop, x, y)`: bounding box first, then the scanline even-odd count.
pub fn in_loop(l: &Loop2, x: f64, y: f64) -> bool {
    if x < l.x0 || x > l.x1 || y < l.y0 || y > l.y1 {
        return false;
    }
    let n = l.xs.len();
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (yi, yj) = (l.ys[i], l.ys[j]);
        if (yi > y) != (yj > y) && x < ((l.xs[j] - l.xs[i]) * (y - yi)) / (yj - yi) + l.xs[i] {
            inside = !inside;
        }
        j = i;
    }
    inside
}
