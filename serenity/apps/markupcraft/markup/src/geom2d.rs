//! `geom2d.js` — the plane-geometry helpers that the apps each typed again (MarkupCraft 0.10 PERF.74). Pure functions.
//!
//!   point_in_polygon(x, y, pts)   even-odd ray cast over pts = [(x, y), …] (the ring is closed by itself; edges are
//!                                 half-open, bottom/left in, top/right out)
//!   point_in_ring(x, y, ring)     the same ray cast over ring = [[x, y], …]
//!   signed_area(pts)              shoelace area of [(x, y), …], counter-clockwise positive, the sum taken from point 0
//!   ring_area(ring)               the same over [[x, y], …]
//! Array vectors (dot, cross, length, …) are in `geomvec`.

/// Is (x, y) inside the polygon `pts` (not repeated at the end)? Fewer than 3 points is never inside.
pub fn point_in_polygon(x: f64, y: f64, pts: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let n = pts.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let p = pts[i];
        let q = pts[j];
        if (p.1 > y) != (q.1 > y) && x < ((q.0 - p.0) * (y - p.1)) / (q.1 - p.1) + p.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// `point_in_polygon` over `[[x, y], …]` points: the same arithmetic, the same edge answers.
pub fn point_in_ring(x: f64, y: f64, ring: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = ring.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let p = ring[i];
        let q = ring[j];
        if (p[1] > y) != (q[1] > y) && x < ((q[0] - p[0]) * (y - p[1])) / (q[1] - p[1]) + p[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Signed shoelace area of [(x, y), …] (counter-clockwise positive). The terms are added from point 0 in order.
pub fn signed_area(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len();
    let mut s = 0.0f64;
    for i in 0..n {
        let p = pts[i];
        let q = pts[(i + 1) % n];
        s += p.0 * q.1 - p.1 * q.0;
    }
    s / 2.0
}

/// `signed_area` over `[[x, y], …]`.
pub fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    let mut s = 0.0f64;
    for i in 0..n {
        let p = ring[i];
        let q = ring[(i + 1) % n];
        s += p[0] * q[1] - p[1] * q[0];
    }
    s / 2.0
}
